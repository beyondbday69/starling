//! Port of `punchy.client.api.ArmLooks`: how an arm *looks* —
//! the texture, overlay layers and flame sprites other mods
//! supply (`armTexture` / `armOverlays` / `armFlames` looks),
//! which model layers are hidden (`hideLayers`), which arms go
//! back to Minecraft (`useMinecraftHandsFor`), whether hands are
//! hidden entirely, and the `drawOnArm` handlers that paint onto
//! the arm while it is drawn.
//!
//! Layer bits and the minecraft-hands answer are cached per arm
//! for 1 ms (Java's `KEEP_NANOS`), like the other API caches.
//! Overlays gather in registration order and are then regrouped
//! so the *last* contributing registration's layers end up
//! first (Java's `FROM` reversal: later registrations paint
//! under earlier ones' additions, per its ordering loop).
//!
//! Divergences: Java's `ArmDraw` carried live host objects
//! (player model, model parts, the vertex sink, the pose stack);
//! the port's [`ArmDrawNow`] carries the snapshot data plus
//! opaque host handles (`u64`, 0 = none) for those objects —
//! the render glue that owns the real objects maps the handles.
//! Java's `keepsSkin` consulted `ApiRegistry.minecraftHandsWanted`;
//! the port computes the same answer locally from the
//! `MINECRAFT_HANDS` suppliers and [`hand_for`].

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use crate::api::punchy_api::{ArmOverlays, ArmTexture, Flames};
use crate::client::api::kinds;
use crate::client::state::snapshot::PlayerSnapshot;

/// Java's `KEEP_NANOS`.
const KEEP: Duration = Duration::from_millis(1);

/// The draw context Java's `ArmLooks.ArmDrawNow` implemented
/// (`PunchyApi.ArmDraw`): everything a `drawOnArm` handler may
/// read about the arm being drawn right now. Host objects are
/// opaque handles (see the module note).
#[derive(Clone, Debug)]
pub struct ArmDrawNow {
    pub player: PlayerSnapshot,
    pub left_arm: bool,
    pub partial_tick: f32,
    pub light: i32,
    pub overlay: i32,
    pub slim: bool,
    /// Opaque handle of the host pose stack.
    pub pose_stack: u64,
    /// Opaque handle of the host vertex sink.
    pub sink: u64,
    /// Opaque handle of the host player model.
    pub player_model: u64,
    /// Opaque handle of the host arm model part.
    pub arm_part: u64,
    /// Opaque handle of the host sleeve model part.
    pub sleeve_part: u64,
    pub through_minecraft: bool,
}

impl Default for ArmDrawNow {
    fn default() -> Self {
        Self {
            player: PlayerSnapshot::default(),
            left_arm: false,
            partial_tick: 0.0,
            light: 0,
            overlay: 0,
            slim: false,
            pose_stack: 0,
            sink: 0,
            player_model: 0,
            arm_part: 0,
            sleeve_part: 0,
            through_minecraft: false,
        }
    }
}

/// The `PunchyApi.ArmDraw` view of this draw context. The scalar
/// accessors forward to the fields; the host objects are carried
/// as opaque handles (see the struct note), so the
/// `TransformablePart` accessors answer `None` — handlers needing
/// the live parts sit behind the Stage 4b render boundary, exactly
/// as `ItemDraw` documents.
impl crate::api::punchy_api::ArmDraw for ArmDrawNow {
    fn player(&self) -> &PlayerSnapshot {
        &self.player
    }

    fn left_arm(&self) -> bool {
        self.left_arm
    }

    fn partial_tick(&self) -> f32 {
        self.partial_tick
    }

    fn light(&self) -> i32 {
        self.light
    }

    fn overlay(&self) -> i32 {
        self.overlay
    }

    fn slim(&self) -> bool {
        self.slim
    }

    fn pose_stack(&self) -> Option<&crate::client::access::transformable_part::TransformablePart> {
        None
    }

    fn sink(&self) -> Option<&crate::client::access::transformable_part::TransformablePart> {
        None
    }

    fn player_model(
        &self,
    ) -> Option<&crate::client::access::transformable_part::TransformablePart> {
        None
    }

    fn arm_part(&self) -> Option<&crate::client::access::transformable_part::TransformablePart> {
        None
    }

    fn sleeve_part(&self) -> Option<&crate::client::access::transformable_part::TransformablePart> {
        None
    }

    fn through_minecraft(&self) -> bool {
        self.through_minecraft
    }
}

impl ArmDrawNow {
    pub fn player(&self) -> &PlayerSnapshot {
        &self.player
    }

    pub fn left_arm(&self) -> bool {
        self.left_arm
    }

    pub fn partial_tick(&self) -> f32 {
        self.partial_tick
    }

    pub fn light(&self) -> i32 {
        self.light
    }

    pub fn overlay(&self) -> i32 {
        self.overlay
    }

    pub fn slim(&self) -> bool {
        self.slim
    }

    pub fn pose_stack(&self) -> u64 {
        self.pose_stack
    }

    pub fn sink(&self) -> u64 {
        self.sink
    }

    pub fn player_model(&self) -> u64 {
        self.player_model
    }

    pub fn arm_part(&self) -> u64 {
        self.arm_part
    }

    pub fn sleeve_part(&self) -> u64 {
        self.sleeve_part
    }

    pub fn through_minecraft(&self) -> bool {
        self.through_minecraft
    }
}

struct State {
    bits: [i32; 2],
    bits_at: [Option<Instant>; 2],
    hands: [bool; 2],
    hands_at: [Option<Instant>; 2],
    current_left: bool,
    gathered: ArmOverlays,
    overlays: ArmOverlays,
    // Java records the per-slot origin slots; the port's gather pass
    // reads them back only through `gathered`, so the raw array is
    // write-only here.
    #[allow(dead_code)]
    from: [usize; 9],
    overflow_reported: bool,
    flames_now: Option<Flames>,
    draw: ArmDrawNow,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        bits: [0; 2],
        bits_at: [None, None],
        hands: [false; 2],
        hands_at: [None, None],
        current_left: false,
        gathered: ArmOverlays::default(),
        overlays: ArmOverlays::default(),
        from: [0; 9],
        overflow_reported: false,
        flames_now: None,
        draw: ArmDrawNow::default(),
    });
}

fn arm_index(left_arm: bool) -> usize {
    if left_arm { 0 } else { 1 }
}

fn support() -> bool {
    crate::current_config().built_in_mod_support_effective()
}

/// Java's `ArmLooks.begin`: open the draw context for one arm.
#[allow(clippy::too_many_arguments)]
pub fn begin(
    player: &PlayerSnapshot,
    left_arm: bool,
    slim: bool,
    partial_tick: f32,
    light: i32,
    player_model: u64,
    arm_part: u64,
    sleeve_part: u64,
    sink: u64,
    through_minecraft: bool,
) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.current_left = left_arm;
        let draw = &mut state.draw;
        draw.player = player.clone();
        draw.left_arm = left_arm;
        draw.slim = slim;
        draw.partial_tick = partial_tick;
        draw.light = light;
        draw.player_model = player_model;
        draw.arm_part = arm_part;
        draw.sleeve_part = sleeve_part;
        draw.sink = sink;
        draw.through_minecraft = through_minecraft;
    });
}

/// Java's `ArmLooks.sleevePart`: the current draw's sleeve part
/// handle.
pub fn sleeve_part() -> u64 {
    STATE.with(|state| state.borrow().draw.sleeve_part)
}

/// Java's `ArmLooks.textureFor`: the first counting texture look
/// that returns a texture wins.
pub fn texture_for(player: &PlayerSnapshot, left_arm: bool) -> Option<ArmTexture> {
    if kinds::ARM_TEXTURE.is_empty() {
        return None;
    }
    let support = support();
    for reg in kinds::ARM_TEXTURE.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(player, left_arm)));
        match result {
            Ok(Some(texture)) => return Some(texture),
            Ok(None) => {}
            Err(_) => kinds::ARM_TEXTURE.drop_reg(reg),
        }
    }
    None
}

/// Whether any counting `useMinecraftHands` supplier holds
/// (the no-arm half of Java's
/// `ApiRegistry.minecraftHandsWanted`).
fn minecraft_hands_global() -> bool {
    if kinds::MINECRAFT_HANDS.is_empty() {
        return false;
    }
    let support = support();
    for reg in kinds::MINECRAFT_HANDS.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)()));
        match result {
            Ok(true) => return true,
            Ok(false) => {}
            Err(_) => kinds::MINECRAFT_HANDS.drop_reg(reg),
        }
    }
    false
}

/// Java's `ArmLooks.keepsSkin`: the arm keeps the player's skin
/// unless a texture look supplies a real replacement texture
/// (and the arm is not going back to Minecraft anyway).
pub fn keeps_skin(player: &PlayerSnapshot, left_arm: bool) -> bool {
    if kinds::ARM_TEXTURE.is_empty() {
        return true;
    }
    let wanted = minecraft_hands_global() || hand_for(player, left_arm);
    if wanted {
        return true;
    }
    match texture_for(player, left_arm) {
        None => true,
        Some(texture) => texture.texture().is_none(),
    }
}

/// Java's `ArmLooks.overlaysFor`: the arm's overlay layers,
/// gathered from every counting look and regrouped (see the
/// module note). `None` when no layer was contributed or the
/// overlays layer itself is hidden.
pub fn overlays_for(player: &PlayerSnapshot, left_arm: bool) -> Option<ArmOverlays> {
    if kinds::ARM_OVERLAYS.is_empty() || hides(player, left_arm, 512) {
        return None;
    }
    let support = support();
    // Gather (the looks write into the shared gathered set, as
    // Java's GATHERED).
    let mut from = [0usize; 9];
    let mut contributors = 0usize;
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.gathered.clear();
    });
    for reg in kinds::ARM_OVERLAYS.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let before = STATE.with(|state| state.borrow().gathered.size());
        // The look writes into the shared gathered set; take it
        // out for the call so the state is never borrowed across
        // a callback (partial writes survive a panic, as Java's
        // shared GATHERED kept them).
        let mut gathered = STATE.with(|state| std::mem::take(&mut state.borrow_mut().gathered));
        let result = catch_unwind(AssertUnwindSafe(|| {
            (reg.value)(player, left_arm, &mut gathered);
        }));
        STATE.with(|state| state.borrow_mut().gathered = gathered);
        let after = STATE.with(|state| state.borrow().gathered.size());
        if result.is_err() {
            kinds::ARM_OVERLAYS.drop_reg(reg);
        }
        if after > before && contributors < from.len() - 1 {
            from[contributors] = before;
            contributors += 1;
        }
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.gathered.size() == 0 {
            return None;
        }
        if state.gathered.overflowed() && !state.overflow_reported {
            state.overflow_reported = true;
            log::warn!(
                "Punchy: more than {} layers were asked for on one arm; those of the lowest priorities were left out",
                8
            );
        }
        state.overlays.clear();
        from[contributors] = state.gathered.size();
        for l in (0..contributors).rev() {
            for idx in from[l]..from[l + 1] {
                let texture = state.gathered.texture(idx).to_string();
                let color = state.gathered.color(idx);
                let bright = state.gathered.full_bright(idx);
                state.overlays.add(&texture, color, bright);
            }
        }
        Some(state.overlays.clone())
    })
}

/// Java's `ArmLooks.stateFlamesFor`: the first counting flame
/// look that returns flames wins.
pub fn state_flames_for(player: &PlayerSnapshot, left_arm: bool) -> Option<Flames> {
    if kinds::ARM_FLAMES.is_empty() {
        return None;
    }
    let support = support();
    for reg in kinds::ARM_FLAMES.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(player, left_arm)));
        match result {
            Ok(Some(flames)) => return Some(flames),
            Ok(None) => {}
            Err(_) => kinds::ARM_FLAMES.drop_reg(reg),
        }
    }
    None
}

/// Java's `ArmLooks.flamesNow`: stash the flames the state
/// machines decided for this frame.
pub fn flames_now(flames: Option<Flames>) {
    STATE.with(|state| state.borrow_mut().flames_now = flames);
}

/// Java's `ArmLooks.takeFlames`: take the stashed flames.
pub fn take_flames() -> Option<Flames> {
    STATE.with(|state| state.borrow_mut().flames_now.take())
}

/// Java's `ArmLooks.drawsOnArm`: any draw handler is
/// registered.
pub fn draws_on_arm() -> bool {
    !kinds::DRAW_ON_ARM.is_empty()
}

/// Java's `ArmLooks.drawOnArm`: run the draw handlers over the
/// current draw context, with the pose-stack handle and overlay
/// recorded first.
pub fn draw_on_arm(pose_stack: u64, overlay: i32) {
    let draw = STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.draw.pose_stack = pose_stack;
        state.draw.overlay = overlay;
        state.draw.clone()
    });
    let support = support();
    for reg in kinds::DRAW_ON_ARM.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(&draw)));
        if result.is_err() {
            kinds::DRAW_ON_ARM.drop_reg(reg);
        }
    }
}

/// Java's `ArmLooks.layers`: the OR of every counting layer
/// look's hidden-layer bits for this arm (cached 1 ms).
pub fn layers(player: &PlayerSnapshot, left_arm: bool) -> i32 {
    if kinds::HIDE_LAYERS.is_empty() {
        return 0;
    }
    let i = arm_index(left_arm);
    let now = Instant::now();
    let cached = STATE.with(|state| {
        let state = state.borrow();
        match state.bits_at[i] {
            Some(at) if now.duration_since(at) < KEEP => Some(state.bits[i]),
            _ => None,
        }
    });
    if let Some(bits) = cached {
        return bits;
    }
    let support = support();
    let mut bits = 0i32;
    for reg in kinds::HIDE_LAYERS.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(player, left_arm)));
        match result {
            Ok(value) => bits |= value,
            Err(_) => kinds::HIDE_LAYERS.drop_reg(reg),
        }
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.bits[i] = bits;
        state.bits_at[i] = Some(now);
    });
    bits
}

/// Java's `ArmLooks.hides`: one layer bit is hidden.
pub fn hides(player: &PlayerSnapshot, left_arm: bool, layer: i32) -> bool {
    layers(player, left_arm) & layer != 0
}

/// Java's `ArmLooks.handFor`: any counting
/// `useMinecraftHandsFor` condition holds for this arm (cached
/// 1 ms).
pub fn hand_for(player: &PlayerSnapshot, left_arm: bool) -> bool {
    if kinds::MINECRAFT_HANDS_FOR.is_empty() {
        return false;
    }
    let i = arm_index(left_arm);
    let now = Instant::now();
    let cached = STATE.with(|state| {
        let state = state.borrow();
        match state.hands_at[i] {
            Some(at) if now.duration_since(at) < KEEP => Some(state.hands[i]),
            _ => None,
        }
    });
    if let Some(flag) = cached {
        return flag;
    }
    let support = support();
    let mut flag = false;
    for reg in kinds::MINECRAFT_HANDS_FOR.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(player, left_arm)));
        match result {
            Ok(true) => {
                flag = true;
                break;
            }
            Ok(false) => {}
            Err(_) => kinds::MINECRAFT_HANDS_FOR.drop_reg(reg),
        }
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.hands[i] = flag;
        state.hands_at[i] = Some(now);
    });
    flag
}

/// Java's `ArmLooks.handsHidden`: any counting `hideHands`
/// supplier holds.
pub fn hands_hidden() -> bool {
    if kinds::HIDE_HANDS.is_empty() {
        return false;
    }
    let support = support();
    for reg in kinds::HIDE_HANDS.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)()));
        match result {
            Ok(true) => return true,
            Ok(false) => {}
            Err(_) => kinds::HIDE_HANDS.drop_reg(reg),
        }
    }
    false
}

/// Java's `ArmLooks.drawing`: note which arm is being drawn.
pub fn drawing(left_arm: bool) {
    STATE.with(|state| state.borrow_mut().current_left = left_arm);
}

/// Java's `ArmLooks.drawingLeft`.
pub fn drawing_left() -> bool {
    STATE.with(|state| state.borrow().current_left)
}

/// Java's `ArmLooks.clear`: forget the cached layer bits and
/// hands answers.
pub fn clear() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.bits_at = [None, None];
        state.hands_at = [None, None];
    });
}
