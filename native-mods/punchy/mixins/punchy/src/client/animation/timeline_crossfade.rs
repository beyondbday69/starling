//! Port of `punchy.client.animation.TimelineCrossfade`: a tree of pose
//! sources that crossfades between timelines. A `Leaf` samples one pose; a
//! `Blend` mixes two nodes with a smoothstep over its duration and then
//! collapses to the target; a `Shift` offsets a node's time and expression
//! time; a `TrackOverride` replaces the tracks a replacement pose owns and
//! delegates the rest. Sampling a track a node does not own yields the
//! identity value.
//!
//! Java's inner classes are an enum here; samplers are shared closures
//! (`Rc<dyn Fn>`), the mixers likewise.

use std::collections::HashSet;
use std::rc::Rc;

/// Java's `Sampler<T>`: samples one track at a time and an expression time.
pub type Sampler<T> = Rc<dyn Fn(&str, f32, f32) -> T>;
/// Java's `Mixer<T>`.
pub type Mixer<T> = Rc<dyn Fn(T, T, f32) -> T>;

/// Java's `Pose<T>` record: the tracks a pose owns and how to sample them.
#[derive(Clone)]
pub struct Pose<T> {
    pub tracks: Rc<HashSet<String>>,
    pub sampler: Sampler<T>,
}

impl<T> Pose<T> {
    pub fn new(tracks: HashSet<String>, sampler: Sampler<T>) -> Self {
        Self {
            tracks: Rc::new(tracks),
            sampler,
        }
    }
}

enum Node<T> {
    Leaf(Pose<T>),
    Blend {
        from: Box<Node<T>>,
        to: Box<Node<T>>,
        duration: f32,
        elapsed: f32,
        previous_elapsed: f32,
        tracks: HashSet<String>,
    },
    Shift {
        source: Box<Node<T>>,
        time_offset: f32,
        expression_offset: f32,
        tracks: HashSet<String>,
    },
    TrackOverride {
        source: Box<Node<T>>,
        replacement: Pose<T>,
        tracks: HashSet<String>,
    },
}

impl<T> Node<T> {
    fn tracks(&self) -> &HashSet<String> {
        match self {
            Node::Leaf(pose) => &pose.tracks,
            Node::Blend { tracks, .. } | Node::Shift { tracks, .. } => tracks,
            Node::TrackOverride { tracks, .. } => tracks,
        }
    }

    fn is_transitioning(&self) -> bool {
        match self {
            Node::Leaf(_) => false,
            Node::Blend { .. } => true,
            Node::Shift { source, .. } => source.is_transitioning(),
            Node::TrackOverride { source, .. } => source.is_transitioning(),
        }
    }
}

/// Java's `TimelineCrossfade<T>`.
pub struct TimelineCrossfade<T> {
    identity: Rc<dyn Fn() -> T>,
    mixer: Mixer<T>,
    root: Node<T>,
}

impl<T> TimelineCrossfade<T> {
    pub fn new(source: Pose<T>, identity: Rc<dyn Fn() -> T>, mixer: Mixer<T>) -> Self {
        Self {
            identity,
            mixer,
            root: Node::Leaf(source),
        }
    }

    /// Java's `retarget`: crossfade to a new pose over `seconds`, or cut
    /// straight to it when `seconds <= 0`.
    pub fn retarget(&mut self, target: Pose<T>, seconds: f32) {
        let leaf = Node::Leaf(target);
        if seconds > 0.0 {
            let tracks = union(self.root.tracks(), leaf.tracks());
            let from = std::mem::replace(&mut self.root, Node::Leaf(empty_pose()));
            self.root = Node::Blend {
                from: Box::new(from),
                to: Box::new(leaf),
                duration: seconds,
                elapsed: 0.0,
                previous_elapsed: 0.0,
                tracks,
            };
        } else {
            self.root = leaf;
        }
    }

    /// Java's `replaceTracks`: overlay a pose's tracks over the current
    /// tree (a no-op for a trackless replacement).
    pub fn replace_tracks(&mut self, replacement: Pose<T>) {
        if replacement.tracks.is_empty() {
            return;
        }
        let tracks = union(self.root.tracks(), &replacement.tracks);
        let source = std::mem::replace(&mut self.root, Node::Leaf(empty_pose()));
        self.root = Node::TrackOverride {
            source: Box::new(source),
            replacement,
            tracks,
        };
    }

    /// Java's `shiftTimeline`.
    pub fn shift_timeline(&mut self, time_offset: f32, expression_offset: f32) {
        if time_offset == 0.0 && expression_offset == 0.0 {
            return;
        }
        let tracks = self.root.tracks().clone();
        let source = std::mem::replace(&mut self.root, Node::Leaf(empty_pose()));
        self.root = Node::Shift {
            source: Box::new(source),
            time_offset,
            expression_offset,
            tracks,
        };
    }

    /// Java's `tick`: advance blends; a finished blend collapses to its
    /// target node.
    pub fn tick(&mut self, seconds: f32) {
        let root = std::mem::replace(&mut self.root, Node::Leaf(empty_pose()));
        self.root = tick_node(root, seconds.max(0.0));
    }

    pub fn is_transitioning(&self) -> bool {
        self.root.is_transitioning()
    }

    pub fn tracks(&self) -> &HashSet<String> {
        self.root.tracks()
    }

    /// Java's `sample` (partial ticks clamped to 0..=1).
    pub fn sample(&self, track: &str, time: f32, expression_time: f32, partial_ticks: f32) -> T {
        self.sample_node(
            &self.root,
            track,
            time,
            expression_time,
            partial_ticks.clamp(0.0, 1.0),
        )
    }

    fn sample_node(
        &self,
        node: &Node<T>,
        track: &str,
        time: f32,
        expression_time: f32,
        partial_ticks: f32,
    ) -> T {
        match node {
            Node::Leaf(pose) => {
                if pose.tracks.contains(track) {
                    (pose.sampler)(track, time, expression_time)
                } else {
                    (self.identity)()
                }
            }
            Node::Blend {
                from,
                to,
                duration,
                elapsed,
                previous_elapsed,
                ..
            } => {
                let raw =
                    (previous_elapsed + (elapsed - previous_elapsed) * partial_ticks) / duration;
                let f = raw.clamp(0.0, 1.0);
                let smooth = f * f * (3.0 - 2.0 * f);
                let a = self.sample_node(from, track, time, expression_time, partial_ticks);
                let b = self.sample_node(to, track, time, expression_time, partial_ticks);
                (self.mixer)(a, b, smooth)
            }
            Node::Shift {
                source,
                time_offset,
                expression_offset,
                ..
            } => self.sample_node(
                source,
                track,
                time + time_offset,
                expression_time + expression_offset,
                partial_ticks,
            ),
            Node::TrackOverride {
                source,
                replacement,
                ..
            } => {
                if replacement.tracks.contains(track) {
                    (replacement.sampler)(track, time, expression_time)
                } else {
                    self.sample_node(source, track, time, expression_time, partial_ticks)
                }
            }
        }
    }
}

fn tick_node<T>(node: Node<T>, seconds: f32) -> Node<T> {
    match node {
        Node::Leaf(_) => node,
        Node::Blend {
            from,
            to,
            duration,
            elapsed,
            ..
        } => {
            let from = tick_node(*from, seconds);
            let previous_elapsed = elapsed;
            let elapsed = (duration).min(elapsed + seconds);
            if previous_elapsed >= duration {
                return *to;
            }
            let tracks = union(from.tracks(), to.tracks());
            Node::Blend {
                from: Box::new(from),
                to,
                duration,
                elapsed,
                previous_elapsed,
                tracks,
            }
        }
        Node::Shift {
            source,
            time_offset,
            expression_offset,
            ..
        } => {
            let source = tick_node(*source, seconds);
            let tracks = source.tracks().clone();
            Node::Shift {
                source: Box::new(source),
                time_offset,
                expression_offset,
                tracks,
            }
        }
        Node::TrackOverride {
            source,
            replacement,
            ..
        } => {
            let source = tick_node(*source, seconds);
            let tracks = union(source.tracks(), &replacement.tracks);
            Node::TrackOverride {
                source: Box::new(source),
                replacement,
                tracks,
            }
        }
    }
}

fn union(first: &HashSet<String>, second: &HashSet<String>) -> HashSet<String> {
    let mut set = first.clone();
    set.extend(second.iter().cloned());
    set
}

/// A trackless placeholder pose used when moving nodes out of the tree;
/// never sampled (its sampler yields through the identity path only when
/// a caller samples a track mid-retarget, which cannot happen).
fn empty_pose<T>() -> Pose<T> {
    Pose {
        tracks: Rc::new(HashSet::new()),
        sampler: Rc::new(|_, _, _| panic!("empty crossfade pose sampled")),
    }
}
