# Punchy port — Stage 2 notes (animation engine core)

Stage 2 ports the animation *engine*: the clip registry and resolution,
the pose handler's playback core, the intent coordinator, the item
animation bookkeeping, and all 46 `client/state` machines — everything
that decides *which clip plays and what pose it produces*, with nothing
rendering yet. The engine is driven by data (`PlayerSnapshot`), ticked
by the host glue at `native_tick`, and stepped at `native_frame`.

## Java → Rust correspondence

### `client/animation/` remainder

| Java | Rust | Notes |
| --- | --- | --- |
| `PunchyAnimationManager` | `src/client/animation/punchy_animation_manager.rs` | Clip registry + resolution (`resolveHandedClip`, `resolveNamedClip`, `resolveTypeFallbackClip`, the full `buildTypeClipAliases` table, `normalizeTypeKey`), `clipSpeedMultiplier` (with `ANIMATION_SPEED`, default 5.5, as a field), item/equip override states with the ordered effect application, dual-handed window logic, and the sound *scan* (names queued, playback is Stage 6). Java's statics become the manager object the engine owns. |
| `PoseHandler` | `src/client/animation/pose_handler.rs` | Playback core: play/play-at-time/blend-from-current, stop/blend-out/reset, secondary (overlap) clip, looping and hold-on-last-frame, blend-in (0.2 s default, smooth/back/strong-out-back easings) and slow blend-out (1.8 s), the tick (equip/consume/fixed clip speed rules, `anim_speed_<value>` timeline speed), sampling and pose matrices. The track sampler is a direct port of Java's `original$sampleTrack` channel logic over the Stage 1 keyframe model, including the ZYX/XYZ euler rules and the mace/trident/crossbow name exceptions. |
| `AnimationIntentCoordinator` | `src/client/animation/animation_intent_coordinator.rs` | One pending intent per tick; highest priority wins, ties go to the later request (Java's `>=`). Priorities: ActionVariation 10, Equip 20, Mining 60, Attack 70, SustainedUse 80, TwoHandedUse 90, SafetyStop 100. Java's `Runnable` is the `Intent` data enum. |
| `ItemAnimationManager` | `src/client/animation/item_animation_manager.rs` | Per-arm active clips/types and action states, per-hand forced types (`forceTypeOnce`/`consumeForcedType`), persistent actions, idle clip/time tracking. Its clock is injected (Java reads `System.nanoTime()`), so tests are deterministic. |
| `AnimationSoundCursor` | `src/client/animation/animation_sound_cursor.rs` | Playback-identity (clip name + playback id) cursor; `advance` returns the newly entered time ranges, including the loop-wrap two-range case and the lead-in inclusion. |
| `SoundNames` | `src/client/animation/sound_names.rs` | `playable(name)` with the warn-once behaviour for unknown names. |
| `InspectSound` | `src/client/animation/inspect_sound.rs` | The 1-second pending window between an inspect request and its playback flush; clock injected. |
| `AnimationPoseMatrices` | `src/client/animation/animation_pose_matrices.rs` | `direct_v2`, `v2_grip`, `legacy_grip`, `blend` over the new `Mat4`. |
| `TimelineCrossfade` | `src/client/animation/timeline_crossfade.rs` | The generic Leaf/Blend/Shift/TrackOverride node tree with smoothstep blending and finished-blend collapsing. |
| (JOML `Matrix4f`) | `src/client/animation/data/mat4.rs` | Column-major 4×4: TRS compose/decompose, multiply, invert (identity fallback on singular, as JOML's invert leaves garbage — the port picks the safe value and notes it here). |

### `client/access/`

| Java | Rust | Notes |
| --- | --- | --- |
| `TransformablePart` | `src/client/access/transformable_part.rs` | The data holder only: explicit transform, blended grip transform, and the 9-float `DirectPoseBase`. Horizon has no `ModelPart`; the Stage 3 adapter keeps one of these per part and applies it at render time. |

### `client/state/` — all 46 files

Every Java file has a same-named Rust module under
`src/client/state/`. Each machine is a struct the engine owns
(`client/engine.rs`'s `StateMachines`), ticked in a fixed order with
the snapshot, a read-only `EngineCtx` (registry + what the handlers
are doing), the item manager, and an intent list. Behaviour notes per
group:

- **Trackers** (`AttackActionTracker`, `MiningActionTracker`,
  `UseActionTracker`, `InspectActionTracker`,
  `TriggerableActionTracker`): one-shot records with consume
  semantics, fed from the snapshot's event fields (Java's mixin/input
  events, as data).
- **Attack**: per-swing clip choice — critical → family
  (mace/trident/spear) → combo variations → handed `attack`, with the
  `attack_1..5` variation fallback when the pack has no plain
  `attack`. ATTACK priority.
- **Mining**: style clips (`mining_foward` [sic] / `mining_sideways` /
  `mining_digging`) looped at MINING priority; the mining-use family
  while a use is held; blend-out stop when mining ends.
- **Shield / Bow / Crossbow / Trident / Spear / Consume / UseItem**:
  the sustained-use machines. Shield keeps Java's visual hold (use
  key still down with a shield in hand). Crossbow applies the
  `CrossbowTime` charge fit (25 vanilla ticks, cap 5×) as a speed
  intent while drawing. Trident throws pick the loyalty/riptide clip
  via `ChargedThrow`; spear walks poses 1→2→3 by use ticks at
  TWO_HANDED_USE. Consume runs the eat/drink start→loop→end families.
  `UseItemStateMachine` is the generic path for uses no specialised
  machine owns, over the `useItem` alias chain.
- **HandEquip**: the out→in sequence per hand from `StackDiff`
  changes, with the incoming item forced via the equip override
  during hand-in (overrides apply immediately, as Java sets them
  directly — the one intent kind that bypasses arbitration).
- **Inspect / Triggerable**: one-shots through
  `CustomAnimationResolver` (forced type → type fallback table →
  handed clip name). Inspect also sets the source hand and cues
  `InspectSound` on the play request.
- **Locomotion**: `MovementStateMachine` keeps Java's derived state
  (speed tier, walk phase, air ticks — its procedural pose math is
  render-time, Stage 3); `KeyframeLocomotionStateMachine` plays the
  `punchy_moves_*` family by direction/tier as the base layer.
- **Posture/ambient**: swimming (on the *swim handler*, via
  `PlayRequest::swim`), falling, climb, crawl, boat (paddles +
  rowing), horse (mount/idle/loop), fire (`put_out_fire`), dry-out,
  mud (state + drag factor only — it feeds the pose pass), wake-up,
  walk-on-water (start/loop/end for the main hand's arm; see gaps),
  container-close, interface delay, offhand visual state, idle.
- **Support**: `StackDiff`, `ViewedClips`, `CrossbowTime`,
  `ThrowUse`, `ChargedThrow`, `TriggerableKeyResolver`,
  `TriggerableKeybinds` (built-in `inspect` definition),
  `ApiEntries` (the Stage 7 API's entry table, as data),
  `CustomAnimationResolver`, `snapshot` (below).

### Engine aggregate and glue

- `src/client/engine.rs` — `PunchyEngine`: manager + item manager +
  coordinator + machines. `tick(snapshot)` runs the machines,
  arbitrates, applies the winner, then updates item overrides and the
  sound scan and flushes the inspect sound, in Java's order.
  `frame(dt, partial)` advances both handlers and merges their pose
  matrices (swim first, primary wins). `debug_state()` is the
  one-line dump behind the debug command.
- `src/lib.rs` — the shared engine lives in a thread-local (the
  engine holds `Rc` clips and every hook runs on the game thread):
  `ensure_engine` / `engine_tick` / `engine_frame` /
  `engine_debug_state`.
- Glue (bundle-only, like sibling mods): `runtime.rs` (module
  `punchy_glue`) builds the snapshot and holds the `Game` methods;
  `frame.rs` / `tick.rs` / `command.rs` / `commands.rs` are the
  `native_frame` / `native_tick` / `native_command` /
  `native_commands` helpers; `horizon-mixin.toml` gained the `glue`
  module and the four injections. `/punchy` in chat dumps the
  engine's current clip/state (the debug surface; the command name
  follows the sibling mods' literal-command pattern).

## The state snapshot

`PlayerSnapshot` (in `src/client/state/snapshot.rs`, Stage 2's first
file) is the engine's only input: every field is one read the Java
machines make of `Minecraft`/`LocalPlayer`/`ItemStack`, taken at the
tick. The glue's mapping:

- Held stacks: `game.inventory[game.selected]` and `game.offhand`
  (`ItemStack.item` id + `count`).
- Use state: `game.using.is_some()`, `game.used_hand()`, use-key and
  attack-key levels (`game.left`/`game.right` + gamepad actions, the
  sibling mods' `attack_held`/`use_held` idiom).
- Player record: velocity (converted to yaw-relative
  forward/strafe), `ground.on_ground`, `shift_key_down`/
  `local_crouching`, `swimming`, `fluids.was_touching_water`,
  `last_climbable`, `pose == Pose::Swimming` (crawling),
  `fall_flying` (gliding), `auto_spin_attack_ticks` (riptide).
- Edges the tick hook cannot see directly are derived glue-side:
  attack-press edge → swing/attack events (critical from the falling
  test), mining edges from `game.mining`, use-tick counting, fall
  distance accumulated from vertical speed.

### Snapshot gaps vs Java

- **Events with no hook yet**: `inspect_event`, `triggerable_event`,
  `container_closed_event`, `woke_event` stay unset — they need the
  key/screen injections (Stage 5). The inspect/triggerable/
  container-close/wake-up machines are complete but dormant in-game
  until then; they are fully exercised by tests.
- **Item components**: the held-stack view at these hooks exposes id
  + count, so `use_animation` is approximated from the item id
  (shield/bow/crossbow/trident/spear), `charged_crossbow`,
  `has_loyalty`, `has_riptide`, `on_cooldown` read false, and
  food/drink uses are not recognised (the consume machine waits on a
  component read). `kinetic_weapon` is name-based (`*_spear`).
- **Riding**: no vehicle read is proven at these hooks, so
  `riding = None` — the boat/horse machines are dormant in-game.
- **Body/environment**: health/food ratios, desert/rain/day,
  shallow-water, mud, wetness/heat read defaults; the ambient
  machines keyed on them (dry-out partly, walk-on-water, mud) are
  dormant in-game. `main_arm` reads Right (no proven main-arm read).
  `screen_open` is the pause flag only. `mining_style` reads 0
  (forward) — Java derives it from the targeted face and motion.
- **Frame partial ticks**: the frame glue passes 0.0 (the frame hook
  exposes elapsed time, not the partial tick); pose matrices are
  sampled at the tick boundary. Nothing renders them yet.

## Deferred items

- **PoseHandler render-time machinery** (from the Stage 2 design):
  pose rebase, variation loops, arm-tuning suppression, compat idle,
  and the Stage 7 API blend hooks are not in the playback core; they
  belong with the render pass (Stage 3) and the API (Stage 7).
- **Tuning/config-driven branches**: per-item custom clips and
  tuning entries in `CustomAnimationResolver`, the equip machine's
  per-item equip clips and dual-wield mirroring, hand blacklists
  (the manager's check reads config), and `ANIMATION_SPEED` as a
  user setting — all Stage 5. The resolver chain has the tuning step
  marked where it slots in.
- **Walk-on-water offhand sequence**: Java runs both hands'
  sequences; the port runs the main hand's on the primary handler
  (the offhand sequence wants the render-time second-arm plumbing,
  Stage 3).
- **Sound playback**: the manager scans and queues sound names
  exactly as Java's cursor dictates; actually playing them is
  Stage 6. `ArmClipPulses` (Java's pulse side-channel in
  `updateSoundEffects`) is not ported — it feeds Stage 6/7 effects.
- **Item override side convention**: Java's `hide_item` effect hides
  the arm opposite the source arm because its states are keyed by
  rendered side; the port keys states by arm and reproduces the
  mapping as written, flagged here because the rendered-side
  convention only becomes testable in Stage 3.
- **Consume contention edge**: if a consume start play loses
  arbitration, the machine advances to the loop on the next tick
  rather than retrying the start (Java retries through its handler
  ownership checks). Rare and cosmetic.
- The glue (`runtime.rs` and the hook helpers) compiles only under
  the native-mod build, like every sibling bundle's glue; it is not
  covered by the mod crate's `cargo test` or the desktop
  `cargo check -p horizon-client`. It uses only game reads the
  sibling bundles already make at these hooks.

## Verification

- `cargo test` in `native-mods/punchy`: 4 tests pass — the Stage 1
  loader counts (229 clips / 706 tracks / 49,056 keyframes; 1/1/15)
  and expressions/easing, plus the Stage 2 `tests/engine_drive.rs`:
  a scripted snapshot sequence (idle → sword swing → bow draw and
  release → shield block → mining → swimming → a 40-tick mixed tail)
  asserting the selected clips (`attack*`, `use_bow*`, `use_shield`,
  `mining*`, swim handler `swiming`) and that every pose matrix from
  every frame is finite, and a no-world quiet test.
- `cargo fmt --check` clean; no compiler warnings in the mod crate.
- `cargo check -p horizon-client` (desktop): no diagnostics mention
  punchy (the bundle's module/glue are only injected by the
  native-mod build); the known pre-existing `options.rs`
  `draw_wardrobe_preview` desktop error is unchanged.
