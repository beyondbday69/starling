# Punchy port — Stage 4a notes (third-person, portable half)

Stage 4 splits in two: **4a** (this stage) ports everything third-person that
runs on the hooks the host already has — the third-person animation manager,
the boat module, and the posing-feeding parts of the replay package — and
feeds the snapshot **real riding state** from the host. **4b** is everything
that needs a host render-pose hook that does not exist yet; it is *not*
started here, and this note is its design input (see "Stage 4b" below).

No client code was changed in 4a except the mod's own glue
(`mixins/punchy/runtime.rs`, snapshot building only).

## What is live now

- **Third-person manager** — ticked by the engine every game tick. It syncs
  with the first-person handler by clip name and computes per-frame pose
  matrices, which the glue stores (`lib.rs`: `LAST_TP_POSES` /
  `last_third_person_pose()`). The `/punchy` debug command now reports
  `tp=<clip> tp_playing=<bool> tp_manual=<clip>` alongside the boat fields.
  Only the *application* of the TP matrices to the player model is missing
  (4b) — with the shipped data the sync idles anyway: `player_3_p` ships
  exactly one clip (`say_hi`, playable via `play_manual`), and no first-person
  clip has a third-person namesake, exactly as in Java.
- **Riding snapshot** — fully live (next section).
- **Boat driver** — ticked by the engine after the state machines whenever
  the snapshot says the player rides a boat in first person: arm
  free/busy/hidden arbitration, stow logic, handoffs, `BoatHands`
  publication, and the `oar_row` family playing on the swim handler, all
  from the snapshot. The render-time halves of the boat module (rigs'
  view-space math, paddle posing, clearance) are ported and take the
  frame's view data as parameters (`BoatViewFrame`); nothing consumes
  their output until 4b.
- **Replay logic** — `ViewedHands`/`ReplayHands` are complete and
  unit-tested but **not driven in game**: no hook supplies a *viewed*
  player's state (that input only exists at the replay render entry,
  which is 4b). The engine holds a `ReplayHands` ready for it.

## Java → Rust correspondence

### Third-person manager

| Java | Rust |
|---|---|
| `client/animation/PunchyThirdPersonAnimationManager.java` | `client/animation/punchy_third_person_animation_manager.rs` — statics → `PunchyThirdPersonAnimationManager` owned by the engine; `POSE_HANDLER` → `pose_handler`, `ALL_CLIPS` → the `third_person` `ClipRegistry` |
| `client/animation/io/PunchyThirdPersonAnimationLoader.java` | Stage 1 (`client/animation/io/punchy_third_person_animation_loader.rs`); its output previously reached only the load counts — `ensure_engine` now passes it into `PunchyEngine::with_animations` |
| `client/render/PunchyThirdPersonAnimator.java` | Stage 3 stub (`client/render/punchy_third_person_animator.rs`) — unchanged; the manager above is the clip-selection half it lacked |

Engine wiring: `PunchyEngine.third_person`, ticked after the intent
arbitration (Java ticks it from its own client-tick mixin);
`PunchyEngine::third_person_frame(partial)` produces the matrices the glue
stores each frame.

### Boat (`client/boat/`, 11 files)

Java's classes are statics reading `Minecraft`; the port's are structs the
`BoatDriver` owns, tick-fed by the snapshot, with render-time functions
taking `BoatViewFrame` (view rotation, boat heading/bounds, eye offset,
FOV, aspect, partial) as a parameter — Java read all of it at draw time.

| Java | Rust | Status |
|---|---|---|
| `BoatDriver` | `boat/boat_driver.rs` | **Live** (tick). Substitutions at Java defaults: config flags → `config_*` fields (Stage 5), `ItemAsks.offArmVisible()` → `off_arm_visible: None` (Stage 7), `ClipExtras.of(...)` → no extras (Stage 7), visual offhand → snapshot off-hand, `isDualHandedPoseActive` → manager dual-window test at interpolated time |
| `BoatHands` | `boat/boat_hands.rs` | Live (driver-owned state) |
| `RowingRig` | `boat/rowing_rig.rs` | Tick half live (steer/arms/clips/drive); render half (`oar_placement`, `turn_with_pitch`, `to_head_view_*`, stroke/rest times) ported, parameter-fed, unconsumed until 4b |
| `OarRig` | `boat/oar_rig.rs` | Ported in full, **disabled upstream**: Java's `ON = false`, `active()` hardcoded false — kept false. Tick integration runs (the driver ticks it); `pose`/`arm` operate on `PaddlePart` / matrices for 4b |
| `ArmHandoff` | `boat/arm_handoff.rs` | State machine live (driver ticks it); `pose()` ported as a pure function over caller-supplied matrices (Java installed it as the `BuiltInArmPose` callback — installation is Stage 7 API + 4b application) |
| `OarGrip` + `ClipExtras.Oar` shape | `boat/oar_grip.rs` (`OarSetup`) | Live with defaults; setup stays unset until Stage 7 parses clip extras → `in_hand()` false, the free-oar path is the live one, as in Java for clips without oar extras |
| `BoatPaddles` | `boat/boat_paddles.rs` | Item rules live; `posed()` ported over `PaddlePart`s (4b supplies the real model parts) |
| `PaddleView` | `boat/paddle_view.rs` | Ported; the `ArmPoses.viewToPose` conversion is the one identity seam (Stage 7 `ArmPoses`), and its output has no consumer until 4b |
| `OarClearance` | `boat/oar_clearance.rs` | Ported in full; frame begun from `BoatViewFrame` |
| `Boats` | `boat/boats.rs` | Entity reads → snapshot fields (below); `push()` → `BoatHands` itself is the published state; `posed()` → `BoatPaddles::posed`; `framePartial()` → explicit parameters. Also defines `BoatViewFrame` and `PaddlePart` |
| `HandsFree` | `boat/hands_free.rs` | Documented no-op: reflection over `LocalPlayer.handsBusy` has no equivalent — the host hand pass the port hooks never consults a hands-busy flag |

Also: `PoseHandler` gained the four small Java surface points the boat and
replay code sets — `set_loop_speed_params`, `set_ignore_dual_handed`,
`request_clear_arm` / `request_blend_in_arm` (queued one-shot arm masks,
drained by `take_arm_requests` at the application boundary),
`set_blend_in_real_time_next`, and `stop_immediate_with_smooth_blend_out`
(delegates to the normalized blend-out; the duration parameter is not
modelled by the Rust handler). `Mat4`/`Vec3`/`Quat` gained the JOML
operations the boat math uses (`transform_position/direction`,
local translate/rotate/scale, `rotation_to`, vector rotate/dot/cross).

### Replay (`client/replay/`, 9 files + the resolver)

| Java | Rust | Status |
|---|---|---|
| `ReplayHands` | `replay/replay_hands.rs` | Decision logic live (clock, catch-up ticking, scoping veto, per-arm takes); the final `ViewedArms.draw` call is the 4b boundary |
| `ViewedHands` | `replay/viewed_hands.rs` | **Live logic**, driven from a `ViewedSnapshot`; `pose(parts)` → `pose_matrices()` (same layer order: off, main, swim). `LiveSprings` reflection is a no-op here (viewed layers never touch the local machines) |
| `ViewedClock` | `replay/viewed_clock.rs` | Live; weak-reference keys → caller-supplied ids |
| `SwingWatch` | `replay/swing_watch.rs` | Live |
| `Gait` | `replay/gait.rs` | Live (pure math) |
| `ViewedItems` | `replay/viewed_items.rs` | Live; no item registry in the logic crate, so non-empty ids build a snapshot directly (Java fell back to empty for unknown ids — the 4b boundary resolves ids against the real registry) |
| `state/ViewedClips` (the resolver `ViewedHands` uses) | `replay/viewed_clips.rs` | Live on the handed path; the tuning-entry path (`custom(...)`) returns nothing until Stage 5's tuning config exists — Java's behaviour with an empty config. **Note:** Stage 2's `state/viewed_clips.rs` is a *different* class's port (the seen-clips tracker) despite the name; the resolver lives here because only the replay package uses it |
| `ViewedArms` | `replay/viewed_arms.rs` | **Not ported** — render submission (rig building + avatar layers + submit collector); 4b |
| `HeldItem` | `replay/held_item.rs` | **Not ported** — one vanilla render call; 4b |
| `ArmSteps` | `replay/arm_steps.rs` | **Not ported** — reflection into the vanilla FP renderer; no equivalent surface in the host. `ReplayHands` takes `steps_ready` as an input |

## Riding snapshot status — LIVE

The Stage 2 snapshot hardcoded `riding = None`. The host already exposes
everything at the existing tick hook; the glue
(`mixins/punchy/runtime.rs::punchy_snapshot`) now fills:

| Snapshot field | Host source |
|---|---|
| `riding` | `Game.riding: Option<u32>` (ridden vehicle id) matched against `Game.boats` / `Game.carts` / `Game.mobs` by `id`: boat → `Boat`; minecart → `Minecart`; mob whose `kind.id` is an equine (`minecraft:horse`, `donkey`, `mule`, `skeleton_horse`, `zombie_horse`, `camel` — Java's `AbstractHorse`) → `Horse`; any other mob → `Other` |
| `boat_paddle_left/right` | `Boat::paddle_state(side)` — the host boat's own method, Java's `AbstractBoat.getPaddleState` |
| `boat_rowing_time[side]` (new) | `Boat::rowing_time(side, 1.0)` — Java's `getRowingTime(side, 1)` |
| `boat_input[4]` (new) | `Boat.input` — `[left, right, up, down]` as the boat captured them; the driver's reverse-steering branch reads `down` |
| `mount_speed` | horizontal length of the vehicle's `velocity` (boat/cart/mob) |
| `first_person` (new) | `Game.camera_type.is_first_person()` — the gate `BoatDriver` applies |

Consequences: the Stage 2 `BoatRowingStateMachine` and
`HorseRidingStateMachine` now run on real input in game (they were
snapshot-starved before), and the Stage 4a boat driver is live on the same
fields. **Nothing riding-related remains dormant.** Deliberately *not* in
the snapshot: view yaw/pitch and vehicle yaw — Java reads those at render
time, so the port's render-time functions take them via `BoatViewFrame`
instead of freezing them at tick time.

## Stage 4b — what remains blocked, and the hook it needs

Blocked on the host render-pose hook (per `~/workspace/punchy-port/HOOKS.md`,
the 12 "needs new host hook" mixins):

- **Player/entity render pose (5):** `AvatarRendererMixin`,
  `LivingEntityRendererMixin`, `LevelRendererMixin`,
  `FishingHookRendererMixin`, `FishingLineCameraMixin`.
- **Boat render (3):** `AbstractBoatRendererMixin`,
  `AbstractBoatModelMixin`, `BoatRenderStateMixin`.
- **Minecart render (2):** `AbstractMinecartRendererMixin`,
  `MinecartRenderStateMixin`.
- **Interaction events (2):** `MultiPlayerGameModeMiningMixin`,
  `MultiPlayerGameModeAttackMixin` (mining/attack *events*; the sustained
  states are already snapshot-readable and live).

Concretely, 4a work that stops at that boundary:

1. TP pose matrices are computed and stored per frame but never applied
   to the player model (needs the Avatar/LivingEntity render-pose
   surface).
2. Boat render-time posing (`RowingRig`/`OarRig`/`ArmHandoff::pose`/
   `PaddleView`/`OarClearance` outputs, `BoatPaddles::posed` over real
   `left_paddle`/`right_paddle` model parts) has no consumer.
3. The replay package's draw side (`ViewedArms`, `HeldItem`) and its
   in-game driver: `ReplayHands::takes_arm` returns the decision, but no
   hook calls it for a viewed player, and `ViewedArms` has nothing to
   submit into.
4. The boat driver's queued arm requests on the swim handler
   (`request_clear_arm` / `request_blend_in_arm`) are recorded, never
   drained.

### What a host render-pose hook must expose (design input for 4b)

At the render tail for an entity being drawn (at minimum: the local
player in third person, any player the camera follows, and the ridden
boat/minecart), with the frame's partial tick:

- **Inputs:** the entity id and kind; the model part tree by name
  (`body`, `head`, `left_arm`, `right_arm`, `left_leg`, `right_leg`,
  `item_left`, `item_right`, …; for boats `left_paddle`/`right_paddle`
  + hull parts; for minecarts the cart body), each part's current
  local transform (translation, XYZ rotation, visibility/skip flags)
  readable *and writable*; the held-item anchors for both hands; the
  view frame (camera/view rotation, eye position, FOV, window aspect)
  — the data `BoatViewFrame` already models; and whether this draw is
  the first-person hand pass, the third-person body, or a viewed
  player's hands.
- **Outputs / contract:** the mod writes part transforms (absolute
  local TRS per part, the shape `PoseHandler::pose_matrices` already
  produces per bone) and part visibility, and may request a held item
  be drawn with a given matrix (the `HeldItem` case). Application
  order must be after vanilla posing (and after the host's own skin
  layers), so a mod pose replaces rather than fights the vanilla one
  — the same post-transform position Stage 3's hand hook occupies for
  first person.
- **Events (the other two mixins):** mining-start/stop and attack
  dispatches as tick-side events to mods would retire the snapshot's
  edge reconstruction for those two, but they are independent of the
  render-pose surface and can land separately.

## Verification

- `cargo test` in `native-mods/punchy`: **24 passing** — the previous 11
  (engine drive 2, builtin load 2, Stage 3 render 7) plus 13 new in
  `tests/stage4_third_person.rs`: TP manual play over the shipped
  `say_hi`, TP sync by name over shared FP/TP clip names, TP sync
  stopping on a namesake-less FP clip, boat driver rowing / reverse /
  leaving on synthetic riding snapshots (including the Java interplay
  where the dual-handed FP `rowing` clip keeps the off arm off its oar
  until it ends), rowing-rig drive/phase, viewed clock catch-up rules,
  swing-watch edges, gait walk/landing, viewed-hands swing/swim, and
  the replay entry decision.
- `cargo fmt` clean; the mod crate builds with no warnings.
- `cargo check -p horizon-client` (the bundle compiled into the client,
  glue included): see the stage report — zero diagnostics mentioning
  punchy; the known pre-existing desktop-only `draw_wardrobe_preview`
  error in `options.rs` is unrelated and expected.
