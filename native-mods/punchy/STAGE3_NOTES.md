# Punchy port — Stage 3 notes (first-person hands & items posing)

Stage 3 ports the FP hand/item posing pipeline: the packages
`client/render` (45 files), `client/renderer/layer`, `client/model`,
`client/modelparts` (+ `util`), `client/bedrockitems` (14),
`client/glow` (9) and `client/fixes` (13) — 100+ new Rust files under
`mixins/punchy/src/client/…`, one per Java file — plus the Stage 3
`TransformablePart` adapter (`client/access/part_adapter.rs`), the
frame-pose storage in `lib.rs`, and three new host injections.

## How a pose reaches the screen

1. `native_frame` (existing Stage 2 hook) now also builds the frame's
   `FramePose` (`engine_frame_pose` in lib.rs): the engine's merged
   pose matrices are composed over the player geo
   (`assets/punchy/geo/player.geo.json`, staged into the bundle's
   `data/` for `native_data!`) by `render::punchy_player_renderer` —
   per side, an arm delta and a grip delta (arm chain · grip bone) as
   view-space matrices via `render::render_pipelines_bridge`, plus
   the camera bone converted by `render::camera_animation_state`
   (Java's exact recipe: translation ×0.0625 with x negated; ZYX
   euler with x negated and y/z swapped and negated). The pose is
   stored thread-locally; the frame's later hooks read it instead of
   re-advancing playback.
2. The hand pass post-transforms the vanilla vertices (below).
3. `native_camera_shake` adds the camera pose's shake degrees and
   offset to the host's `NativeShake`.

## Injection points (horizon-mixin.toml)

All three mirror the sibling Hold My Items bundle's proven rows
verbatim (same targets, kinds and bindings):

- `hand_render` — HEAD of
  `horizon_client::game::totem::Game<'_>::item_activation_geometry`,
  helper `hand.rs`, bindings `game: &Game = self`, `partial: f32`,
  `out: &mut Vec<Vertex>`. This is the point after `hand_geometry`
  has filled `out` with the vanilla hand pass and before the totem
  pop draws on top. **Punchy does not replace the buffer** (HMI
  does): it post-transforms the vanilla vertices by the frame's
  pose deltas, so an identity pose leaves the buffer untouched and
  the vanilla pass renders byte-identical — the safety property.
  The vertices are in camera-relative world space; each is taken
  back to view space with the inverse of
  `sway.to_world(partial, &view)` (the same matrix `hand_geometry`
  converted with), classified, transformed, and put back.
  Classification is a heuristic — the buffer carries no per-vertex
  part ids: side by view-space x against the ±0.64 arm anchors;
  arm vs item by the arm box around the anchor
  (|x − anchor| < 0.17, y < −0.25, z > −0.5). Normals are rotated
  through the same conjugation. Guards mirror HMI's (first person,
  `Screen::Playing`, not spectator/sleeping/scoping/dead, GUI
  shown). **In-game visual verification is still owed** — the
  classification and the view-delta conversion can only be judged
  on screen; neither can be checked from the build machine.
- `shake` — HEAD of `native_hooks::Game::native_camera_shake`,
  helper `camera.rs`; adds pitch/yaw/roll/offset when the camera
  pose is active and `native_playing()`.
- `key` — HEAD of `native_hooks::Game::native_key`, helper
  `key.rs`; a press of the bare key `i` sets the snapshot's
  inspect edge. Java binds `key.punchy.inspect` to GLFW_KEY_I (73)
  by default; the host hook has no per-mod keybind registration,
  so the glue matches the default key's name (normalised through
  `fixes::key_names`). A user-rebound inspect key will not fire
  until Stage 5's settings can carry the binding name.

## Snapshot: now real vs still approximated

Now real (read at the tick, the same reads the game's own
`item_use_state` makes):

- Item components: `has_loyalty` / `has_riptide` from
  `stack.enchantment_level(...)`; `charged_crossbow` from the
  stack data's `charged` projectiles; `kinetic_weapon` from the
  `kinetic_weapon()` component (spear-name fallback kept);
  `use_animation` resolved like the game (fixed per-item →
  consumable component via `item_sync::consumable` →
  blocks-attacks component/prototype → kinetic spear) and named
  with Java's `ItemUseAnimation` names; `use_duration_ticks` from
  the consumable's seconds or the vanilla fixed durations
  (72000 bow/trident/spear).
- `main_arm` from `settings.main_hand_left` (was hardcoded right).
- `inspect_event` from the key injection (consumed once).
- Frame partial ticks from `clock.fraction()` (was 0.0).

Still approximated / unset:

- `on_cooldown`: no cooldown read exists at these hooks; stays
  false (the machines use it only to suppress re-triggers).
- `triggerable_event`: the pending slot exists and the snapshot
  consumes it, but no definitions are bound yet — pack/user
  triggerables arrive with Stage 5's tuning surface (the built-in
  definition table in `state::triggerable_keybinds` has only
  `inspect`, which the inspect path already covers).
- The held stack's custom name is not in the snapshot (it has no
  field); Bedrock definition matching by `customName` (the gift)
  reads names at the render layer when that wiring lands (below).
- Riding kind stays `None` (unchanged from Stage 2; third-person
  territory, Stage 4).

## Bedrock items (punchycake)

The full subsystem is ported and tested host-side: definition
parsing (items / customName / geo / texture / animations /
modelPartsAnimation / display / bone_emission / bone_physics /
particles with the `clip@seconds` split), geo + animation loaders,
the per-hand animation manager (hand-in → idle → action →
hand-out), the item renderer (display · bind · clip-pose
composition), the axolotl/puffer physics machines, plain-texture
items, and variants. What is **not** wired in game yet: submitting
custom geometry — the host's hand pass has no hook for a mod to
add its own item geometry (the same frozen render boundary noted
in Stage 2 for Hold My Items), so in game the cake/gift still
render as vanilla items while their definitions, animations and
physics compute in the ported system. Wiring them needs either a
host geometry hook or a rebuild-the-buffer pass like HMI's; that
is a Stage 4/7 decision, not a Stage 3 gap in the ported code.

## Deferred

- Third-person application: `render::punchy_third_person_animator`
  computes poses over the third-person set, but applying them
  needs the render-pose host hook (Stage 4, as in HOOKS.md).
- The in-hand proxy renderers (boat/chest/minecart/creature
  buckets) and the glow pass compute their plans/poses in the
  ported modules; submitting that geometry has the same host-hook
  limit as Bedrock items. The glow *rules* (parse + shading
  resolution) are complete and tested.
- Hand overlays (burn/freeze/mud/sweat): the choice logic and
  stage tables are in `glow::glow_types`; drawing them needs the
  overlay pass (Stage 5 UI surface / host hook).
- Sounds the poses trigger stay queued names (Stage 6 playback).
- Config-driven behaviour (tuning tables, triggerable
  definitions, feature toggles) is Stage 5; the ported modules
  take the tables as data with Java's built-in defaults.

## Verification

- `cargo test` in the bundle: Stage 1 (2) + Stage 2 (2) + Stage 3
  (7 new: cake/gift definition parsing from the shipped assets,
  the punchycake system load, player geo parse — 17 bones —,
  identity pose = identity transform for the bridge and the part
  adapter, empty-frame pose unposed and finite, glow rules
  defaults + parse) — all pass.
- `cargo fmt` clean in the bundle.
- `cargo check -p horizon-client`: zero diagnostics mentioning
  punchy (the known pre-existing desktop error in `options.rs`
  calling the Android-only `draw_wardrobe_preview()` is expected
  and unrelated). The bundle glue compiles only under the
  native-mod build; it mirrors the sibling bundles' patterns
  exactly, and in-game visual verification is still owed.
