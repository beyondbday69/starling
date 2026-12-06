//! Port of `punchy.client.api.ArmPoses`: the arm-pose chain —
//! the per-frame record of where each arm and held item was drawn
//! (eye-space matrices, kept for the *last* completed pass), and
//! the two modifier stages (`root` and `final`) where registered
//! `armPose` modifiers and external arm poses reshape the arm.
//!
//! [`ArmPoseView`] is the concrete pose the modifiers see (Java's
//! private `ArmPoses.Edit`): it accumulates view/local moves,
//! turns and scales per pivot (shoulder / hand / item), then
//! applies them in two passes with Java's clamps — moves capped
//! at [`ARM_POSE_MAX_MOVE`] per axis, total turn per axis capped
//! at [`ARM_POSE_MAX_TURN`] degrees by rescaling, total scale
//! capped to [0.75, 1.25] in log space. Contributions past 24 are
//! counted as overflow and dropped, with Java's once-only
//! warning.
//!
//! [`view_to_pose`] is Java's `ArmPoses.viewToPose` — the real
//! conversion Stage 4's `boat::paddle_view` left as an identity
//! seam: `dest = MODEL_VIEW⁻¹ · view`, valid only once
//! [`hand_pass`] has run this frame.
//!
//! Divergences: Java's scratch matrices/quaternions and the
//! shared `EDIT` are locals here (same math, no cross-call
//! aliasing); `Mat4::invert` is the full inverse where Java used
//! `invertAffine` (identical on the affine matrices this chain
//! handles); Java's `Budget` timing around callbacks is the
//! registry core's concern — panics are caught and the
//! registration dropped, as Java dropped on throw; the
//! re-entrancy `busy` flag Java kept on each `Reg` is a
//! module-local set here. `pivot` with an unknown name panics
//! (Java threw `IllegalArgumentException`), which the modifier
//! runner catches like any other callback failure.

use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use crate::api::punchy_api::ArmPose;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use crate::client::api::built_in_arm_pose;
use crate::client::api::kind::Kind;
use crate::client::api::kinds;
use crate::client::state::snapshot::{Arm, ItemSnapshot, PlayerSnapshot};

/// Java's per-axis move clamp in `Edit.applyView`/`applyLocal`
/// (the `clampMove` bound).
pub const ARM_POSE_MAX_MOVE: f32 = 0.25;
/// Java's per-axis total-turn cap in `Edit.prepare` (degrees).
pub const ARM_POSE_MAX_TURN: f32 = 30.0;
/// Java's `ArmPoses.ARM_LENGTH` (blocks).
pub const ARM_LENGTH: f32 = 0.625;
/// Java's `PIXELS`: model pixels per block, the translation
/// rescale between pose space and world space.
const PIXELS: f32 = 16.0;
/// Java's pass expiry (`PASS_GONE_NANOS`).
const PASS_GONE: Duration = Duration::from_secs(1);

const SHOULDER: usize = 0;
const HAND: usize = 1;
const ITEM: usize = 2;

const TURN_VIEW: u8 = 0;
const TURN_LOCAL: u8 = 1;
const SCALE: u8 = 2;
const MAX_CONTRIBUTIONS: usize = 24;

fn flip_matrix() -> Mat4 {
    Mat4::scaling(Vec3::new(-1.0, -1.0, 1.0))
}

/// Java's `ArmPoses.flip()`: a fresh copy of the hand flip.
pub fn flip() -> Mat4 {
    flip_matrix()
}

#[derive(Clone)]
struct Pass {
    arm_drawn: [bool; 2],
    arm_shown: [bool; 2],
    item_drawn: [bool; 2],
    item_local_known: [bool; 2],
    part_eye: [Mat4; 2],
    arm_eye: [Mat4; 2],
    item_eye: [Mat4; 2],
    item_local: [Vec3; 2],
}

impl Default for Pass {
    fn default() -> Self {
        Self {
            arm_drawn: [false; 2],
            arm_shown: [false; 2],
            item_drawn: [false; 2],
            item_local_known: [false; 2],
            part_eye: [Mat4::IDENTITY; 2],
            arm_eye: [Mat4::IDENTITY; 2],
            item_eye: [Mat4::IDENTITY; 2],
            item_local: [Vec3::ZERO; 2],
        }
    }
}

impl Pass {
    fn clear(&mut self) {
        self.arm_drawn = [false; 2];
        self.arm_shown = [false; 2];
        self.item_drawn = [false; 2];
        self.item_local_known = [false; 2];
    }
}

struct State {
    cur: Pass,
    last: Pass,
    pass_at: Option<Instant>,
    hand_pose: Mat4,
    hand_pose_inverse: Mat4,
    model_view: Mat4,
    have_hand_pose: bool,
    frame_partial: f32,
    failed_once: bool,
    overflow_logged: bool,
    busy: HashSet<String>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        cur: Pass::default(),
        last: Pass::default(),
        pass_at: None,
        hand_pose: flip_matrix(),
        hand_pose_inverse: flip_matrix(),
        model_view: Mat4::IDENTITY,
        have_hand_pose: false,
        frame_partial: 0.0,
        failed_once: false,
        overflow_logged: false,
        busy: HashSet::new(),
    });
}

fn arm_index(left_arm: bool) -> usize {
    if left_arm { 0 } else { 1 }
}

fn pass_gone(state: &State) -> bool {
    match state.pass_at {
        Some(at) => Instant::now().duration_since(at) > PASS_GONE,
        None => true,
    }
}

fn failed(where_: &str) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if !state.failed_once {
            state.failed_once = true;
            log::warn!(
                "Punchy API: the arm pose step {where_} failed, so Punchy kept its own pose; this is logged once"
            );
        }
    });
}

/// Java's `ArmPoses.framePartial`.
pub fn frame_partial() -> f32 {
    STATE.with(|state| state.borrow().frame_partial)
}

/// Java's `ArmPoses.frameStart`: begin a frame's pass; a pass
/// older than a second is forgotten first.
pub fn frame_start(partial_tick: f32) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let now = Instant::now();
        if let Some(at) = state.pass_at {
            if now.duration_since(at) > PASS_GONE {
                state.last.clear();
            }
        }
        state.pass_at = Some(now);
        state.frame_partial = partial_tick;
        state.have_hand_pose = false;
        state.hand_pose = flip_matrix();
        state.hand_pose_inverse = flip_matrix();
        state.model_view = Mat4::IDENTITY;
        state.cur.clear();
    });
}

/// Java's `ArmPoses.frameEnd`: the current pass becomes the last
/// pass.
pub fn frame_end() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let last = std::mem::take(&mut state.last);
        let cur = std::mem::replace(&mut state.cur, last);
        state.last = cur;
    });
}

/// Java's `ArmPoses.handPass`: record the frame's hand pose
/// (`modelView * pose`) and its inverse, enabling
/// [`view_to_pose`].
pub fn hand_pass(pose: Option<Mat4>, model_view: Option<Mat4>) {
    let Some(pose) = pose else { return };
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.model_view = model_view.unwrap_or(Mat4::IDENTITY);
        state.hand_pose = state.model_view.mul(pose);
        state.hand_pose_inverse = state.hand_pose.invert();
        state.have_hand_pose = true;
    });
}

/// Java's `ArmPoses.currentArm`: this frame's arm eye matrix.
pub fn current_arm(left_arm: bool, dest: &mut Mat4) -> bool {
    STATE.with(|state| {
        let state = state.borrow();
        let i = arm_index(left_arm);
        if state.cur.arm_drawn[i] {
            *dest = state.cur.arm_eye[i];
            true
        } else {
            false
        }
    })
}

/// Java's `ArmPoses.viewToPose`: convert a view-space matrix to
/// pose space, `dest = MODEL_VIEW⁻¹ · view`. False until
/// [`hand_pass`] has run this frame. (Stage 4's
/// `boat::paddle_view` seam has this same shape —
/// `view_to_pose(view: Mat4, out: &mut Mat4) -> bool` — and the
/// integrator points it here.)
pub fn view_to_pose(view: Mat4, dest: &mut Mat4) -> bool {
    STATE.with(|state| {
        let state = state.borrow();
        if state.have_hand_pose {
            *dest = state.model_view.invert().mul(view);
            true
        } else {
            false
        }
    })
}

/// Java's `ArmPoses.armMatrix`: the last pass's arm eye matrix,
/// while the arm was drawn and shown and the pass is fresh.
pub fn arm_matrix(left_arm: bool, dest: &mut Mat4) -> bool {
    STATE.with(|state| {
        let state = state.borrow();
        let i = arm_index(left_arm);
        if state.last.arm_drawn[i] && state.last.arm_shown[i] && !pass_gone(&state) {
            *dest = state.last.arm_eye[i];
            true
        } else {
            false
        }
    })
}

/// Java's `ArmPoses.itemMatrix`: the last pass's item eye
/// matrix.
pub fn item_matrix(left_arm: bool, dest: &mut Mat4) -> bool {
    STATE.with(|state| {
        let state = state.borrow();
        let i = arm_index(left_arm);
        if state.last.item_drawn[i] && !pass_gone(&state) {
            *dest = state.last.item_eye[i];
            true
        } else {
            false
        }
    })
}

/// Java's `ArmPoses.currentItemMatrix`: this frame's item eye
/// matrix, unconditionally (Java wrote it into the caller's
/// matrix whether or not the item was drawn).
pub fn current_item_matrix(left_arm: bool) -> Mat4 {
    STATE.with(|state| state.borrow().cur.item_eye[arm_index(left_arm)])
}

/// Java's `ArmPoses.armShown`.
pub fn arm_shown(left_arm: bool) {
    STATE.with(|state| state.borrow_mut().cur.arm_shown[arm_index(left_arm)] = true);
}

/// Java's `ArmPoses.itemRoot`: record the item's eye matrix for
/// a pose, and its position in arm-part space when the arm part
/// is already known.
pub fn item_root(left_arm: bool, pose: Option<Mat4>) {
    let Some(pose) = pose else { return };
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let i = arm_index(left_arm);
        state.cur.item_eye[i] = state.model_view.mul(pose);
        state.cur.item_drawn[i] = true;
        if state.cur.arm_drawn[i] {
            let inverse = state.cur.part_eye[i].invert();
            let point = inverse.transform_position(state.cur.item_eye[i].get_translation());
            if point.is_finite() {
                state.cur.item_local[i] = point;
                state.cur.item_local_known[i] = true;
            }
        }
    });
}

fn scale_translation(m: &mut Mat4, factor: f32) {
    m.m[12] *= factor;
    m.m[13] *= factor;
    m.m[14] *= factor;
}

/// Java's `ArmPoses.finite(Matrix4f)`.
pub fn finite(m: &Mat4) -> bool {
    m.is_finite()
}

/// Java's `ArmPoses.blend`: blend `from` toward `to` by
/// `weight` (TRS-wise; a weight ≥ 1 copies `to`).
pub fn blend(from: &mut Mat4, to: Mat4, weight: f32) {
    if weight >= 1.0 {
        *from = to;
    } else {
        let translation = from.get_translation().lerp(to.get_translation(), weight);
        let scale = from.get_scale().lerp(to.get_scale(), weight);
        let rotation = from
            .get_rotation()
            .normalize()
            .slerp(to.get_rotation().normalize(), weight);
        from.set_trs(translation, rotation, scale);
    }
}

/// Java's `ArmPoses.root`: run the `armPose root` modifiers over
/// the arm's root world matrix and return the reshaped root (or
/// `root_world` unchanged when no modifier contributed, the arm
/// was not drawn last pass, or the result went non-finite).
pub fn root(player: &PlayerSnapshot, left_arm: bool, partial_tick: f32, root_world: Mat4) -> Mat4 {
    if kinds::ARM_POSE_ROOT.is_empty() {
        return root_world;
    }
    let i = arm_index(left_arm);
    let snapshot = STATE.with(|state| {
        let state = state.borrow();
        if !state.last.arm_drawn[i] {
            return None;
        }
        Some((
            state.hand_pose,
            state.last.arm_eye[i],
            state.last.item_drawn[i],
            state.last.item_eye[i],
        ))
    });
    let Some((hand_pose, arm_eye, item_drawn, item_eye)) = snapshot else {
        return root_world;
    };
    let result = catch_unwind(AssertUnwindSafe(|| {
        let mut edit = ArmPoseView::begin(player, left_arm, partial_tick, true, Some(root_world));
        run_modifiers(&kinds::ARM_POSE_ROOT, "armPose root", &mut edit);
        if !edit.any() {
            return root_world;
        }
        edit.prepare();
        let mut wb = root_world;
        scale_translation(&mut wb, 1.0 / PIXELS);
        let mut ee = hand_pose.mul(wb);
        let inverse = ee.invert();
        edit.set_local_pivot_from(SHOULDER, &inverse, arm_eye.get_translation());
        let hand_point = arm_eye.transform_position(Vec3::new(0.0, -ARM_LENGTH, 0.0));
        edit.set_local_pivot_from(HAND, &inverse, hand_point);
        let item_point = if item_drawn {
            item_eye.get_translation()
        } else {
            hand_point
        };
        edit.set_local_pivot_from(ITEM, &inverse, item_point);
        edit.apply_view(&mut ee);
        let hand_pose_inverse = STATE.with(|state| state.borrow().hand_pose_inverse);
        let mut wb = hand_pose_inverse.mul(ee);
        edit.apply_local(&mut wb);
        if !finite(&wb) {
            return root_world;
        }
        scale_translation(&mut wb, PIXELS);
        wb
    }));
    match result {
        Ok(matrix) => matrix,
        Err(_) => {
            failed("root stage");
            root_world
        }
    }
}

/// Java's `ArmPoses.finalStage`: run the built-in pose, the
/// external poses and the `armPose final` modifiers over `world`
/// (in place), then record this frame's part/arm eye matrices.
pub fn final_stage(player: &PlayerSnapshot, left_arm: bool, world: &mut Mat4) {
    let original = *world;
    let result = catch_unwind(AssertUnwindSafe(|| {
        final_stage_inner(player, left_arm, world);
    }));
    if result.is_err() {
        *world = original;
        failed("final stage");
    }
}

fn final_stage_inner(player: &PlayerSnapshot, left_arm: bool, world: &mut Mat4) {
    let i = arm_index(left_arm);
    let (hand_pose, hand_pose_inverse, frame_partial) = STATE.with(|state| {
        let state = state.borrow();
        (
            state.hand_pose,
            state.hand_pose_inverse,
            state.frame_partial,
        )
    });
    let mut wb = *world;
    scale_translation(&mut wb, 1.0 / PIXELS);
    let mut ee = hand_pose.mul(wb);
    let mut flag = false;
    if let Some(source) = built_in_arm_pose::current() {
        flag = built_in(player, left_arm, frame_partial, &mut ee, source);
    }
    if !flag && !kinds::EXTERNAL_ARM_POSE.is_empty() {
        flag = external(player, left_arm, frame_partial, &mut ee);
    }
    let mut edit = ArmPoseView::begin(player, left_arm, frame_partial, false, Some(*world));
    let mut flag1 = false;
    if !kinds::ARM_POSE_FINAL.is_empty() {
        run_modifiers(&kinds::ARM_POSE_FINAL, "armPose final", &mut edit);
        if edit.any() {
            edit.prepare();
            edit.set_local_pivot(SHOULDER, 0.0, 0.0, 0.0);
            edit.set_local_pivot(HAND, 0.0, ARM_LENGTH, 0.0);
            let item_local = STATE.with(|state| {
                let state = state.borrow();
                if state.last.item_local_known[i] {
                    Some(state.last.item_local[i])
                } else {
                    None
                }
            });
            match item_local {
                Some(point) => edit.set_local_pivot(ITEM, point.x, point.y, point.z),
                None => edit.set_local_pivot(ITEM, 0.0, ARM_LENGTH, 0.0),
            }
            edit.apply_view(&mut ee);
            flag = true;
            flag1 = true;
        }
    }
    if flag {
        wb = hand_pose_inverse.mul(ee);
    }
    if flag1 {
        edit.apply_local(&mut wb);
    }
    if flag || flag1 {
        if finite(&wb) {
            *world = wb;
            scale_translation(world, PIXELS);
        } else {
            wb = *world;
            scale_translation(&mut wb, 1.0 / PIXELS);
        }
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.cur.part_eye[i] = state.hand_pose.mul(wb);
        state.cur.arm_eye[i] = state.cur.part_eye[i].mul(flip_matrix());
        state.cur.arm_drawn[i] = true;
    });
}

/// Java's `builtIn`: ask Punchy's own pose for a matrix and
/// blend it into `ee` by the returned weight.
fn built_in(
    player: &PlayerSnapshot,
    left_arm: bool,
    frame_partial: f32,
    ee: &mut Mat4,
    source: crate::api::punchy_api::ExternalArmPose,
) -> bool {
    let mut out = ee.mul(flip_matrix());
    let result = catch_unwind(AssertUnwindSafe(|| {
        source(player, left_arm, frame_partial, &mut out)
    }));
    let weight = match result {
        Ok(weight) => weight,
        Err(_) => {
            built_in_arm_pose::clear();
            failed("Punchy's own arm pose");
            return false;
        }
    };
    if weight > 0.0 && finite(&out) {
        let target = out.mul(flip_matrix());
        blend(ee, target, weight.min(1.0));
        true
    } else {
        false
    }
}

/// Java's `external`: the first counting external pose that
/// returns a positive weight with a finite matrix wins.
fn external(player: &PlayerSnapshot, left_arm: bool, frame_partial: f32, ee: &mut Mat4) -> bool {
    let support = crate::current_config().built_in_mod_support_effective();
    for reg in kinds::EXTERNAL_ARM_POSE.list().iter() {
        if is_busy("externalArmPose", &reg.id) || !reg.counts(support) {
            continue;
        }
        let mut out = ee.mul(flip_matrix());
        set_busy("externalArmPose", &reg.id, true);
        let result = catch_unwind(AssertUnwindSafe(|| {
            (reg.value)(player, left_arm, frame_partial, &mut out)
        }));
        set_busy("externalArmPose", &reg.id, false);
        let weight = match result {
            Ok(weight) => weight,
            Err(_) => {
                kinds::EXTERNAL_ARM_POSE.drop_reg(reg);
                continue;
            }
        };
        if weight > 0.0 {
            if finite(&out) {
                let target = out.mul(flip_matrix());
                blend(ee, target, weight.min(1.0));
                return true;
            }
            log::warn!(
                "Punchy API: an externalArmPose registration returned a matrix with values that are not numbers, so Punchy dropped it"
            );
            kinds::EXTERNAL_ARM_POSE.drop_reg(reg);
        }
    }
    false
}

fn busy_key(kind_name: &str, id: &str) -> String {
    format!("{kind_name}:{id}")
}

fn is_busy(kind_name: &str, id: &str) -> bool {
    STATE.with(|state| state.borrow().busy.contains(&busy_key(kind_name, id)))
}

fn set_busy(kind_name: &str, id: &str, busy: bool) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if busy {
            state.busy.insert(busy_key(kind_name, id));
        } else {
            state.busy.remove(&busy_key(kind_name, id));
        }
    });
}

/// Java's `runModifiers`: call a stage's modifiers in reverse
/// registration order (last registered runs first), each with
/// the pivot reset to the shoulder.
fn run_modifiers(
    kind: &Kind<crate::api::punchy_api::ArmPoseModifier>,
    kind_name: &str,
    edit: &mut ArmPoseView,
) {
    let support = crate::current_config().built_in_mod_support_effective();
    for reg in kind.list().iter().rev() {
        if is_busy(kind_name, &reg.id) || !reg.counts(support) {
            continue;
        }
        set_busy(kind_name, &reg.id, true);
        edit.pivot = SHOULDER;
        let result = catch_unwind(AssertUnwindSafe(|| {
            (reg.value)(edit as &mut dyn ArmPose);
        }));
        set_busy(kind_name, &reg.id, false);
        if result.is_err() {
            kind.drop_reg(reg);
        }
    }
}

/// Java's `ArmPoses.clear`: forget both passes and the hand
/// pose (and the hand points that depend on them).
pub fn clear() {
    crate::client::api::hand_points::clear();
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.cur.clear();
        state.last.clear();
        state.have_hand_pose = false;
        state.hand_pose = flip_matrix();
        state.hand_pose_inverse = flip_matrix();
        state.model_view = Mat4::IDENTITY;
    });
}

/// The concrete arm pose the modifier stages hand to callbacks:
/// Java's `ArmPoses.Edit`, implementing the public
/// `punchy_api::ArmPose` vocabulary. Contributions accumulate
/// until `apply_view` / `apply_local` fold them into a matrix.
pub struct ArmPoseView {
    player: PlayerSnapshot,
    left: bool,
    main_hand: bool,
    partial: f32,
    root_stage: bool,
    rig_source: Option<Mat4>,
    rig_copy: std::cell::Cell<Mat4>,
    pivot: usize,
    move_view: [f32; 3],
    move_local: [f32; 3],
    count: usize,
    overflow: usize,
    kind: [u8; MAX_CONTRIBUTIONS],
    at: [u8; MAX_CONTRIBUTIONS],
    value: [f32; MAX_CONTRIBUTIONS * 3],
    turn_sum: [f32; 6],
    scale_log: f32,
    turn_factor: [f32; 6],
    scale_factor: f32,
    pl: [f32; 9],
}

impl ArmPoseView {
    /// Java's `Edit.begin`: start collecting for one arm at one
    /// stage. `left_handed` (Java read it from `PlayerFacts`) is
    /// the snapshot's main arm being the left arm.
    pub fn begin(
        player: &PlayerSnapshot,
        left_arm: bool,
        partial_tick: f32,
        root_stage: bool,
        rig: Option<Mat4>,
    ) -> Self {
        Self {
            player: player.clone(),
            left: left_arm,
            main_hand: left_arm == (player.main_arm == Arm::Left),
            partial: partial_tick,
            root_stage,
            rig_source: rig,
            rig_copy: std::cell::Cell::new(Mat4::IDENTITY),
            pivot: SHOULDER,
            move_view: [0.0; 3],
            move_local: [0.0; 3],
            count: 0,
            overflow: 0,
            kind: [0; MAX_CONTRIBUTIONS],
            at: [0; MAX_CONTRIBUTIONS],
            value: [0.0; MAX_CONTRIBUTIONS * 3],
            turn_sum: [0.0; 6],
            scale_log: 0.0,
            turn_factor: [1.0; 6],
            scale_factor: 1.0,
            pl: [0.0; 9],
        }
    }

    /// Java's `Edit.any`: anything was contributed at all.
    pub fn any(&self) -> bool {
        self.count > 0 || self.move_view != [0.0; 3] || self.move_local != [0.0; 3]
    }

    /// Java's `Edit.prepare`: compute the turn/scale rescale
    /// factors and report overflow once.
    pub fn prepare(&mut self) {
        for i in 0..6 {
            let f = self.turn_sum[i].abs();
            self.turn_factor[i] = if f > ARM_POSE_MAX_TURN {
                ARM_POSE_MAX_TURN / f
            } else {
                1.0
            };
        }
        self.scale_factor = if self.scale_log < LN_MIN_SCALE {
            LN_MIN_SCALE / self.scale_log
        } else if self.scale_log > LN_MAX_SCALE {
            LN_MAX_SCALE / self.scale_log
        } else {
            1.0
        };
        if self.overflow > 0 {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                if !state.overflow_logged {
                    state.overflow_logged = true;
                    log::warn!(
                        "Punchy API: arm pose modifiers asked for more than {} turns and scales for one arm in a frame; the {} after that were left out (this is logged once)",
                        MAX_CONTRIBUTIONS,
                        self.overflow
                    );
                }
            });
        }
    }

    /// Java's `Edit.setLocalPivot(which, x, y, z)`.
    pub fn set_local_pivot(&mut self, which: usize, x: f32, y: f32, z: f32) {
        self.pl[which * 3] = x;
        self.pl[which * 3 + 1] = y;
        self.pl[which * 3 + 2] = z;
    }

    /// Java's `Edit.setLocalPivot(which, inverse, eyePoint)`:
    /// bring an eye-space point into local space through
    /// `inverse`, falling back to the origin when it goes
    /// non-finite.
    pub fn set_local_pivot_from(&mut self, which: usize, inverse: &Mat4, eye_point: Vec3) {
        let point = inverse.transform_position(eye_point);
        if point.is_finite() {
            self.set_local_pivot(which, point.x, point.y, point.z);
        } else {
            self.set_local_pivot(which, 0.0, 0.0, 0.0);
        }
    }

    fn clamp_move(v: f32) -> f32 {
        v.clamp(-ARM_POSE_MAX_MOVE, ARM_POSE_MAX_MOVE)
    }

    /// Java's `Edit.applyView`: fold the view moves and view
    /// turns into `ee`.
    pub fn apply_view(&self, ee: &mut Mat4) {
        let (fx, fy, fz) = (
            Self::clamp_move(self.move_view[0]),
            Self::clamp_move(self.move_view[1]),
            Self::clamp_move(self.move_view[2]),
        );
        if fx != 0.0 || fy != 0.0 || fz != 0.0 {
            *ee = Mat4::translation(Vec3::new(fx, fy, fz)).mul(*ee);
        }
        for i in 0..self.count {
            if self.kind[i] == TURN_VIEW {
                let pitch = self.value[i * 3] * self.turn_factor[0];
                let yaw = self.value[i * 3 + 1] * self.turn_factor[1];
                let roll = self.value[i * 3 + 2] * self.turn_factor[2];
                let q = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), yaw.to_radians())
                    .mul(Quat::from_axis_angle(
                        Vec3::new(1.0, 0.0, 0.0),
                        pitch.to_radians(),
                    ))
                    .mul(Quat::from_axis_angle(
                        Vec3::new(0.0, 0.0, 1.0),
                        roll.to_radians(),
                    ));
                let j = self.at[i] as usize * 3;
                let pivot = Vec3::new(self.pl[j], self.pl[j + 1], self.pl[j + 2]);
                let pivot_view = ee.transform_position(pivot);
                let t = Mat4::translation(pivot_view)
                    .mul(Mat4::from_trs(Vec3::ZERO, q, Vec3::ONE))
                    .mul(Mat4::translation(pivot_view.scale(-1.0)));
                *ee = t.mul(*ee);
            }
        }
    }

    /// Java's `Edit.applyLocal`: fold the local moves, turns and
    /// scales into `wb`.
    pub fn apply_local(&self, wb: &mut Mat4) {
        let (fx, fy, fz) = (
            Self::clamp_move(self.move_local[0]),
            Self::clamp_move(self.move_local[1]),
            Self::clamp_move(self.move_local[2]),
        );
        if fx != 0.0 || fy != 0.0 || fz != 0.0 {
            *wb = wb.translate_local(Vec3::new(-fx, -fy, fz));
        }
        for i in 0..self.count {
            let j = self.at[i] as usize * 3;
            let pivot = Vec3::new(self.pl[j], self.pl[j + 1], self.pl[j + 2]);
            match self.kind[i] {
                TURN_LOCAL => {
                    let pitch = self.value[i * 3] * self.turn_factor[3];
                    let yaw = self.value[i * 3 + 1] * self.turn_factor[4];
                    let roll = self.value[i * 3 + 2] * self.turn_factor[5];
                    let q = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), (-yaw).to_radians())
                        .mul(Quat::from_axis_angle(
                            Vec3::new(1.0, 0.0, 0.0),
                            (-pitch).to_radians(),
                        ))
                        .mul(Quat::from_axis_angle(
                            Vec3::new(0.0, 0.0, 1.0),
                            roll.to_radians(),
                        ));
                    *wb = wb
                        .mul(Mat4::translation(pivot))
                        .mul(Mat4::from_trs(Vec3::ZERO, q, Vec3::ONE))
                        .mul(Mat4::translation(pivot.scale(-1.0)));
                }
                SCALE => {
                    let f = (self.value[i * 3] * self.scale_factor).exp();
                    *wb = wb
                        .mul(Mat4::translation(pivot))
                        .mul(Mat4::scaling(Vec3::splat(f)))
                        .mul(Mat4::translation(pivot.scale(-1.0)));
                }
                _ => {}
            }
        }
    }

    fn add(&mut self, type_: u8, a: f32, b: f32, c: f32) {
        if self.count >= MAX_CONTRIBUTIONS {
            self.overflow += 1;
            return;
        }
        self.kind[self.count] = type_;
        self.at[self.count] = self.pivot as u8;
        self.value[self.count * 3] = a;
        self.value[self.count * 3 + 1] = b;
        self.value[self.count * 3 + 2] = c;
        self.count += 1;
        if type_ == SCALE {
            self.scale_log += a;
        } else {
            let i = if type_ == TURN_VIEW { 0 } else { 3 };
            self.turn_sum[i] += a;
            self.turn_sum[i + 1] += b;
            self.turn_sum[i + 2] += c;
        }
    }

    /// Whether this view is collecting for the root stage
    /// (Java's `rootStage` field, read by the stages themselves).
    pub fn root_stage(&self) -> bool {
        self.root_stage
    }
}

/// Java's `LN_MIN_SCALE` / `LN_MAX_SCALE`: the log-space scale
/// bounds, ln(0.75) and ln(1.25).
const LN_MIN_SCALE: f32 = -0.287_682_07;
const LN_MAX_SCALE: f32 = 0.223_143_55;

impl ArmPose for ArmPoseView {
    fn left_arm(&self) -> bool {
        self.left
    }

    fn main_hand(&self) -> bool {
        self.main_hand
    }

    fn partial_tick(&self) -> f32 {
        self.partial
    }

    fn player(&self) -> &PlayerSnapshot {
        &self.player
    }

    fn stack(&self) -> Option<&ItemSnapshot> {
        Some(if self.main_hand {
            &self.player.main_hand
        } else {
            &self.player.off_hand
        })
    }

    fn move_view(&mut self, x: f32, y: f32, z: f32) -> &mut dyn ArmPose {
        if x.is_finite() && y.is_finite() && z.is_finite() {
            self.move_view[0] += x;
            self.move_view[1] += y;
            self.move_view[2] += z;
        }
        self
    }

    fn turn_view(&mut self, pitch: f32, yaw: f32, roll: f32) -> &mut dyn ArmPose {
        if pitch.is_finite() && yaw.is_finite() && roll.is_finite() {
            self.add(TURN_VIEW, pitch, yaw, roll);
        }
        self
    }

    fn move_local(&mut self, x: f32, y: f32, z: f32) -> &mut dyn ArmPose {
        if x.is_finite() && y.is_finite() && z.is_finite() {
            self.move_local[0] += x;
            self.move_local[1] += y;
            self.move_local[2] += z;
        }
        self
    }

    fn turn_local(&mut self, pitch: f32, yaw: f32, roll: f32) -> &mut dyn ArmPose {
        if pitch.is_finite() && yaw.is_finite() && roll.is_finite() {
            self.add(TURN_LOCAL, pitch, yaw, roll);
        }
        self
    }

    fn scale(&mut self, factor: f32) -> &mut dyn ArmPose {
        if factor.is_finite() && factor > 0.0 {
            self.add(SCALE, factor.ln(), 0.0, 0.0);
        }
        self
    }

    fn pivot(&mut self, where_: &str) -> &mut dyn ArmPose {
        match where_.trim().to_lowercase().as_str() {
            "shoulder" => self.pivot = SHOULDER,
            "hand" => self.pivot = HAND,
            "item" => self.pivot = ITEM,
            _ => panic!("a pivot is \"shoulder\", \"hand\" or \"item\""),
        }
        self
    }

    fn rig(&self) -> Mat4 {
        if let Some(source) = self.rig_source {
            self.rig_copy.set(source);
        }
        self.rig_copy.get()
    }
}
