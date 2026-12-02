//! Bounded, CPU-only refreshes. The caller owns the cache, admission, and
//! completion installation; each worker owns its own `ItemFx` scratch state.

use std::{
    collections::HashSet,
    num::NonZeroUsize,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
};

use indexmap::IndexMap;

use super::super::style::Style;
use super::cache::{FxCache, Kept, KeptBuffers, RefreshStamp, cacheable};
use super::{FxFrame, FxParts, ItemFx, Mesh};

const MAX_PENDING: usize = 512;
const PER_FRAME: usize = 4;
const MAX_SPARE_SNAPSHOTS: usize = 16;

pub struct FxWorkers {
    channels: Option<Channels>,
    threads: Vec<JoinHandle<()>>,
    pending: HashSet<Arc<str>>,
    wanted: IndexMap<Arc<str>, f32>,
    chosen: Vec<Target>,
    snapshots: Vec<Snapshot>,
    failures: Arc<AtomicUsize>,
}

struct Channels {
    jobs: SyncSender<Job>,
    ready: Receiver<Completion>,
}

struct Target {
    id: Arc<str>,
    error: f32,
    submitted: bool,
}

#[derive(Default)]
struct Snapshot {
    mesh: Mesh,
    frame: FxFrame,
}

struct Job {
    id: Arc<str>,
    stamp: RefreshStamp,
    input: Snapshot,
    look: Arc<Style>,
    parts: FxParts,
    epoch: u32,
    smooth_edges: bool,
    buffers: KeptBuffers,
}

struct Completion {
    id: Arc<str>,
    stamp: RefreshStamp,
    input: Snapshot,
    result: Result<Kept, KeptBuffers>,
}

impl Default for FxWorkers {
    fn default() -> Self {
        let cores = thread::available_parallelism().map_or(1, NonZeroUsize::get);
        Self::new(cores / 6)
    }
}

impl FxWorkers {
    /// Starts one or two workers; requests outside that range are clamped.
    pub fn new(threads: usize) -> Self {
        let threads = threads.clamp(1, 2);
        let (jobs, work) = mpsc::sync_channel(MAX_PENDING);
        let (finished, ready) = mpsc::sync_channel(MAX_PENDING);
        let work = Arc::new(Mutex::new(work));
        let failures = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::with_capacity(threads);
        for n in 1..=threads {
            let work = Arc::clone(&work);
            let finished = finished.clone();
            let count = Arc::clone(&failures);
            match thread::Builder::new()
                .name(format!("Jacaranda effects {n}"))
                .spawn(move || worker(&work, &finished, &count))
            {
                Ok(handle) => handles.push(handle),
                Err(_) => {
                    failures.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        Self {
            channels: Some(Channels { jobs, ready }),
            threads: handles,
            pending: HashSet::new(),
            wanted: IndexMap::new(),
            chosen: Vec::with_capacity(PER_FRAME),
            snapshots: Vec::new(),
            failures,
        }
    }

    /// Records the worst view error for this target in the current frame.
    pub fn want(&mut self, id: &str, staleness: f32) {
        if !staleness.is_finite() || self.pending.contains(id) {
            return;
        }
        if let Some(error) = self.wanted.get_mut(id) {
            *error = error.max(staleness);
        } else {
            self.wanted.insert(Arc::from(id), staleness);
        }
    }

    /// After installing completions, select the next frame's four worst targets.
    /// Equal errors keep first-seen order.
    pub fn choose(&mut self) {
        self.chosen.clear();
        for (id, error) in self.wanted.drain(..) {
            if self.pending.contains(&id) {
                continue;
            }
            let i = self.chosen.partition_point(|target| target.error >= error);
            if i < PER_FRAME {
                if self.chosen.len() == PER_FRAME {
                    self.chosen.pop();
                }
                self.chosen.insert(
                    i,
                    Target {
                        id,
                        error,
                        submitted: false,
                    },
                );
            }
        }
    }

    pub fn chosen(&self, id: &str) -> bool {
        self.chosen.iter().any(|target| &*target.id == id)
    }

    /// Copies a selected target's immutable inputs without blocking for space.
    /// Pass the foreground `ItemFx::smooth_edges` setting for matching geometry.
    pub fn submit(
        &mut self,
        cache: &mut FxCache,
        id: &str,
        mesh: &Mesh,
        look: &Arc<Style>,
        parts: FxParts,
        epoch: u32,
        frame: &FxFrame,
        smooth_edges: bool,
    ) -> bool {
        if self.pending.len() >= MAX_PENDING || self.pending.contains(id) || !cacheable(frame) {
            return false;
        }
        let Some(index) = self
            .chosen
            .iter()
            .position(|target| &*target.id == id && !target.submitted)
        else {
            return false;
        };
        let id = Arc::clone(&self.chosen[index].id);
        let Some(channels) = &self.channels else {
            return false;
        };
        let mut input = self.snapshots.pop().unwrap_or_default();
        input.mesh.copy_from(mesh);
        input.frame.clone_from(frame);
        let job = Job {
            id: Arc::clone(&id),
            stamp: cache.stamp(&id),
            input,
            look: Arc::clone(look),
            parts,
            epoch,
            smooth_edges,
            buffers: cache.spare(),
        };
        match channels.jobs.try_send(job) {
            Ok(()) => {
                // A target holds its slot through its queued completion.
                self.pending.insert(id);
                self.chosen[index].submitted = true;
                true
            }
            Err(mpsc::TrySendError::Full(job) | mpsc::TrySendError::Disconnected(job)) => {
                self.recycle_snapshot(job.input);
                cache.recycle(job.buffers);
                false
            }
        }
    }

    /// Drains ready work on the cache's owner and returns the number installed.
    /// Completions from older resource epochs or invalidated captures are dropped.
    pub fn install(&mut self, cache: &mut FxCache, epoch: u32) -> usize {
        let mut installed = 0;
        while let Some(done) = self.channels.as_ref().and_then(|c| c.ready.try_recv().ok()) {
            installed += usize::from(self.integrate(cache, epoch, done));
        }
        installed
    }

    pub fn failures(&self) -> usize {
        self.failures.load(Ordering::Relaxed)
    }

    fn integrate(&mut self, cache: &mut FxCache, epoch: u32, done: Completion) -> bool {
        self.pending.remove(&done.id);
        self.recycle_snapshot(done.input);
        match done.result {
            Ok(kept) => cache.install(done.id, kept, done.stamp, epoch),
            Err(buffers) => {
                cache.recycle(buffers);
                false
            }
        }
    }

    fn recycle_snapshot(&mut self, mut input: Snapshot) {
        if self.snapshots.len() < MAX_SPARE_SNAPSHOTS {
            // Don't pin old silhouette masks or world conversion closures.
            input.frame = FxFrame::default();
            self.snapshots.push(input);
        }
    }
}

impl Drop for FxWorkers {
    fn drop(&mut self) {
        // Disconnect both queues before joining so a sleeping receiver or a
        // sender with no remaining consumer can leave the worker loop.
        drop(self.channels.take());
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Job {
    fn complete(
        mut self,
        failures: &AtomicUsize,
        build: impl FnOnce(&mut Self) -> Kept,
    ) -> Completion {
        let result = match catch_unwind(AssertUnwindSafe(|| build(&mut self))) {
            Ok(kept) => Ok(kept),
            Err(_) => {
                failures.fetch_add(1, Ordering::Relaxed);
                Err(self.buffers)
            }
        };
        Completion {
            id: self.id,
            stamp: self.stamp,
            input: self.input,
            result,
        }
    }
}

fn worker(work: &Mutex<Receiver<Job>>, finished: &SyncSender<Completion>, failures: &AtomicUsize) {
    let mut fx = ItemFx::default();
    loop {
        // Only dequeue under the mutex. Builds on different workers can overlap.
        let job = work.lock().expect("effect work queue poisoned").recv();
        let Ok(job) = job else { break };
        let done = job.complete(failures, |job| {
            fx.smooth_edges = job.smooth_edges;
            Kept::capture(
                &mut job.buffers,
                &mut fx,
                &mut job.input.mesh,
                &job.look,
                job.parts,
                job.epoch,
                &job.input.frame,
                None,
            )
        });
        if done.result.is_err() {
            fx = ItemFx::default();
        }
        if finished.send(done).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const EPOCH: u32 = 3;

    fn ready(workers: &FxWorkers) -> Completion {
        workers
            .channels
            .as_ref()
            .unwrap()
            .ready
            .recv_timeout(Duration::from_millis(500))
            .expect("effect job did not finish")
    }

    fn submit(workers: &mut FxWorkers, cache: &mut FxCache, id: &str) -> bool {
        workers.submit(
            cache,
            id,
            &Mesh::default(),
            &Arc::new(Style::default()),
            FxParts::OUTLINE,
            EPOCH,
            &FxFrame::default(),
            true,
        )
    }

    #[test]
    fn chooses_four_targets_using_maximum_view_error() {
        let mut workers = FxWorkers::new(1);
        for (id, error) in [
            ("first", 1.5),
            ("second", 1.5),
            ("third", 1.5),
            ("fourth", 1.5),
            ("worst", 2.0),
            ("other", 1.1),
        ] {
            workers.want(id, error);
        }
        workers.want("other", 1.9);
        workers.want("other", 1.1);
        workers.choose();
        for id in ["worst", "other", "first", "second"] {
            assert!(workers.chosen(id));
        }
        for id in ["third", "fourth"] {
            assert!(!workers.chosen(id));
        }
        workers.choose();
        assert!(!workers.chosen("worst"));
    }

    #[test]
    fn completed_targets_keep_the_fresh_mesh_key_and_install_real_effects_on_owner() {
        use super::super::super::particle::QuadKind;
        use super::super::{GlyphView, Material};

        let mut workers = FxWorkers::new(2);
        let mut cache = FxCache::new();
        let mut mesh = Mesh::default();
        // Narrow enough to be captured as Solid, but an isolated masked quad
        // is promoted to a cutout when effects prepare it.
        mesh.add(
            [
                [0.41, 0.2, 0.0],
                [0.59, 0.2, 0.0],
                [0.59, 0.8, 0.0],
                [0.41, 0.8, 0.0],
            ],
            [
                [0.0, 0.0],
                [0.015625, 0.0],
                [0.015625, 0.015625],
                [0.0, 0.015625],
            ],
            [0.0, 0.0, 1.0],
            true,
            0,
        );
        let mut style = Style::default();
        style.halo.enabled = true;
        style.halo.pulse = 0.0;
        style.halo.spin = 0.0;
        style.glyphs.enabled = true;
        let look = Arc::new(style);
        let frame = FxFrame {
            eye: [0.5, 0.5, 2.0],
            eye_known: true,
            pixel: 0.008,
            time: 0.875,
            ..FxFrame::default()
        };
        let parts = FxParts::ALL.without(ItemFx::timed_parts(&look));
        workers.want("item", 1.5);
        workers.choose();
        assert!(workers.submit(
            &mut cache, "item", &mesh, &look, parts, EPOCH, &frame, false
        ));
        let done = ready(&workers);
        assert!(!workers.submit(
            &mut cache, "item", &mesh, &look, parts, EPOCH, &frame, false
        ));
        assert!(
            cache
                .find("item", &mesh, &look, parts, EPOCH, &frame)
                .is_none()
        );
        assert!(workers.integrate(&mut cache, EPOCH, done));
        let kept = cache
            .find("item", &mesh, &look, parts, EPOCH, &frame)
            .unwrap();
        assert_eq!(mesh.quads()[0].kind, QuadKind::Solid);

        let mut fx = ItemFx::default();
        fx.smooth_edges = false;
        let mut direct = Vec::new();
        fx.draw_parts(
            &mut mesh,
            &look,
            &frame,
            &mut |quad| direct.push(quad),
            parts,
        );
        assert_eq!(mesh.quads()[0].kind, QuadKind::Face);
        assert!(
            cache
                .find("item", &mesh, &look, parts, EPOCH, &frame)
                .is_none()
        );
        for material in [Material::Outline, Material::GlowDisc, Material::Halo] {
            assert!(direct.iter().any(|quad| quad.material == material));
        }
        let mut replayed = Vec::new();
        kept.replay(frame.time, &mut |quad| replayed.push(quad));
        assert_eq!(direct, replayed);

        let mut glyphs = Vec::new();
        fx.draw_parts(
            &mut mesh,
            &look,
            &frame,
            &mut |quad| glyphs.push(quad),
            FxParts::GLYPHS,
        );
        assert!(!glyphs.is_empty());
        let mut retained_glyphs = Vec::new();
        let reach = kept
            .glyph_reach()
            .expect("the worker measured the cutout contour");
        fx.draw_parts_with_reach(
            &mut mesh,
            &look,
            &frame,
            &mut |quad| retained_glyphs.push(quad),
            FxParts::GLYPHS,
            GlyphView {
                key: None,
                reach: Some(reach),
            },
        );
        assert_eq!(glyphs, retained_glyphs);
    }

    #[test]
    fn bounds_all_in_flight_work_even_without_draining_completions() {
        let mut workers = FxWorkers::new(1);
        let mut cache = FxCache::new();
        for offset in (0..MAX_PENDING).step_by(PER_FRAME) {
            let targets: [String; PER_FRAME] = std::array::from_fn(|i| (offset + i).to_string());
            for id in &targets {
                workers.want(id, 1.5);
            }
            workers.choose();
            for id in &targets {
                assert!(submit(&mut workers, &mut cache, id));
            }
        }
        let done = ready(&workers);
        workers.want("next", 2.0);
        workers.want("0", 2.0);
        workers.choose();
        assert!(!workers.chosen("0"));
        assert!(!submit(&mut workers, &mut cache, "next"));
        assert!(workers.integrate(&mut cache, EPOCH, done));
        assert!(submit(&mut workers, &mut cache, "next"));
    }

    #[test]
    fn late_completions_cannot_replace_newer_geometry_or_cross_epochs() {
        let mut workers = FxWorkers::new(1);
        let mut cache = FxCache::new();
        for id in ["clear", "epoch", "newer"] {
            workers.want(id, 1.5);
        }
        workers.choose();
        assert!(submit(&mut workers, &mut cache, "clear"));
        cache.clear();
        let done = ready(&workers);
        assert!(!workers.integrate(&mut cache, EPOCH, done));
        assert!(submit(&mut workers, &mut cache, "epoch"));
        let done = ready(&workers);
        assert!(!workers.integrate(&mut cache, EPOCH + 1, done));

        assert!(submit(&mut workers, &mut cache, "newer"));
        let look = Arc::new(Style::default());
        let frame = FxFrame::default();
        let mesh = &mut Mesh::default();
        let parts = FxParts::OUTLINE;
        let latest = cache
            .record(
                "newer",
                &mut ItemFx::default(),
                mesh,
                &look,
                parts,
                EPOCH,
                &frame,
                &mut |_: super::super::FxQuad| {},
            )
            .unwrap();
        let done = ready(&workers);
        assert!(!workers.integrate(&mut cache, EPOCH, done));
        assert!(Arc::ptr_eq(
            &latest,
            &cache
                .find("newer", mesh, &look, parts, EPOCH, &frame)
                .unwrap()
        ));
    }

    #[test]
    fn failed_build_is_counted_and_releases_target_without_installing() {
        let mut workers = FxWorkers::new(1);
        let mut cache = FxCache::new();
        let id: Arc<str> = Arc::from("failed");
        let job = Job {
            id: Arc::clone(&id),
            stamp: cache.stamp(&id),
            input: Snapshot::default(),
            look: Arc::new(Style::default()),
            parts: FxParts::OUTLINE,
            epoch: EPOCH,
            smooth_edges: true,
            buffers: cache.spare(),
        };
        workers.pending.insert(id);
        let done = job.complete(&workers.failures, |_| panic!("test effect build failure"));
        assert!(!workers.integrate(&mut cache, EPOCH, done));
        assert_eq!(workers.failures(), 1);
        workers.want("failed", 1.5);
        workers.choose();
        assert!(submit(&mut workers, &mut cache, "failed"));
    }
}
