//! `Jacaranda`: the mod's state for one run. Styles, rules, the frame clock and
//! the retained effects live here; the game reads them and feeds the frame.

use std::{
    path::Path,
    sync::{Mutex, OnceLock, PoisonError},
    time::Instant,
};

use super::super::core::{
    config::{ConfigIo, JacarandaConfig},
    fx::{FxCache, FxFrame, ItemFx, Mesh, SwingTrails, TrailParticles},
    particle::{Emitters, LightField, ParticleSim},
    rules::Resolver,
};
use super::super::geometry::Silhouettes;
use super::images::Images;
use super::items::QuadSets;

/// `Jacaranda.frameStart`'s frame time cap: a stall doesn't jump the animation.
const MAX_FRAME: f32 = 0.1;
/// `Jacaranda.frameStart` wraps the clock so float precision keeps its precision.
const CLOCK_WRAP: f32 = 3600.0;

pub(in crate::game) struct Jacaranda {
    pub config: JacarandaConfig,
    io: ConfigIo,
    pub resolver: Resolver,
    pub fx: ItemFx,
    pub cache: FxCache,
    /// Captured item models, by baked-model identity: a draw replays its
    /// capture instead of reading the atlas's pixels again (`QuadSet.of`).
    pub quads: QuadSets,
    /// The atlas's pixels decompressed again for the CPU readers item effects
    /// need (quad classification and silhouette cells), with their revision.
    /// `HudAtlas::pixels` lz4-decompresses the whole atlas per call, so the
    /// draws share one copy; it is dropped at the next frame start when no
    /// draw read it, keeping a wide pack's copy out of the steady state.
    pub atlas_pixels: Option<(u64, Vec<u8>)>,
    /// Whether this frame read `atlas_pixels`.
    pub atlas_pixels_used: bool,
    /// The flat GUI outlines' retained records (`GuiOutlines.RECORDS`), apart
    /// from the effects' cache so one item's two captures never replace each
    /// other.
    pub gui_cache: FxCache,
    pub mesh: Mesh,
    pub frame: FxFrame,
    pub silhouettes: Silhouettes,
    pub emitters: Emitters,
    pub trails: SwingTrails,
    /// The particles a swing sheds along its blade and a hit bursts.
    pub trail_particles: TrailParticles,
    pub hit_particles: TrailParticles,
    pub lights: LightField,
    /// This frame's camera, yaw and basis vectors, as the item draws and the
    /// projected light read them.
    pub camera: [f64; 3],
    pub camera_yaw: f32,
    pub camera_forward: [f32; 3],
    pub camera_up: [f32; 3],
    /// `ItemHook.worldM11`: the projection's `m11`, which turns a model-space
    /// length into the pixels it covers.
    pub world_m11: f32,
    /// Seconds of unpaused play since the first frame.
    pub clock: f64,
    /// Seconds since the first frame, wrapped at [`CLOCK_WRAP`].
    pub time: f32,
    /// This frame's step, zero while paused.
    pub dt: f32,
    /// Bumped whenever styles change: retained effects and images rebuild.
    pub generation: u32,
    last: Option<Instant>,
}

static INSTANCE: OnceLock<Mutex<Jacaranda>> = OnceLock::new();

impl Jacaranda {
    fn new(dir: &Path) -> Self {
        let io = ConfigIo::new(dir);
        let config = io.load();
        let resolver = Resolver::new(config.clone());
        let sim = ParticleSim::new(config.performance.max_particles.max(0) as usize);
        Self {
            config,
            io,
            resolver,
            fx: ItemFx::default(),
            cache: FxCache::new(),
            quads: QuadSets::default(),
            atlas_pixels: None,
            atlas_pixels_used: false,
            gui_cache: FxCache::new(),
            mesh: Mesh::default(),
            frame: FxFrame::default(),
            silhouettes: Silhouettes::default(),
            emitters: Emitters::new(sim),
            trails: SwingTrails::default(),
            trail_particles: TrailParticles::new(),
            hit_particles: TrailParticles::new(),
            lights: LightField::default(),
            camera: [0.0; 3],
            camera_yaw: 0.0,
            camera_forward: [0.0, 0.0, -1.0],
            camera_up: [0.0, 1.0, 0.0],
            world_m11: 1.5,
            clock: 0.0,
            time: 0.0,
            dt: 0.0,
            generation: 0,
            last: None,
        }
    }

    /// Run `f` on the run's state, starting it the first time the game draws a
    /// frame. `dir` is the game's `config` folder.
    pub fn with<R>(dir: &Path, f: impl FnOnce(&mut Self) -> R) -> R {
        let state = INSTANCE.get_or_init(|| {
            let started = Self::new(dir);
            log::info!(
                "Jacaranda: loaded {} styles and {} rules",
                started.config.looks.len(),
                started.config.rules.len()
            );
            Mutex::new(started)
        });
        f(&mut state.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Advance the clock and the simulation (`Jacaranda.frameStart`).
    pub fn frame_start(&mut self, paused: bool) {
        let now = Instant::now();
        let elapsed = self
            .last
            .map_or(0.0, |last| (now - last).as_secs_f32())
            .clamp(0.0, MAX_FRAME);
        self.last = Some(now);
        // The atlas copy the item draws decompress serves one frame past its
        // last use: most frames capture nothing, and the copy is as large as
        // the GPU's texture.
        if !self.atlas_pixels_used {
            self.atlas_pixels = None;
        }
        self.atlas_pixels_used = false;
        self.dt = if paused { 0.0 } else { elapsed };
        self.time = (self.time + elapsed) % CLOCK_WRAP;
        self.clock += f64::from(self.dt);
        self.trails.forget(self.clock);
        self.emitters.begin_frame(self.dt, &self.config.performance);
        self.emitters.sim_mut().step(self.dt);
        self.lights.next_frame();
    }

    /// Publish a silhouette cell added this frame to the renderer's images.
    pub fn sync_images(&mut self, images: &mut Images) {
        images.sync_atlas(&mut self.silhouettes);
    }

    /// Keep a new configuration: retained effects and every image rebuild
    /// (`Jacaranda.apply`).
    pub fn apply(&mut self, config: JacarandaConfig) {
        self.config = config.clone();
        self.resolver.set_config(config.clone());
        self.generation = self.generation.wrapping_add(1);
        self.cache.clear();
        self.gui_cache.clear();
        self.silhouettes.clear();
        self.quads.clear();
        self.atlas_pixels = None;
        self.io.save(&config);
    }

    /// A learned palette changes what a rule resolves to, not the palettes
    /// themselves (`Jacaranda.paletteLearned`).
    pub fn palette_learned(&mut self) {
        self.resolver.invalidate();
        self.generation = self.generation.wrapping_add(1);
    }
}
