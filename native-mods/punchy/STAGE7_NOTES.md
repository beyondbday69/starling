# Stage 7 notes — API, compat, platform, and the closing of the port

Stage 7 is the final stage of the Punchy 3.2b → Horizon port. It
ports the API surface other mods and packs program against
(`punchy.api` + `punchy.client.api`, 84 files), the compat package
(33 classes: 11 ported, 22 documented n/a), the platform/entry
layer in its final form, the remaining `input` / `command` /
`debug` surface, and closes every deferral the earlier stages'
notes left open. The notes below are the whole port's story: the
stage correspondence, the deferral closure table, the compat
verdicts, and a final per-package summary of all 591 Java files.

## Java → Rust correspondence (this stage)

| Java | Rust | Notes |
|---|---|---|
| `punchy.api.PunchyApi` | `src/api/punchy_api.rs` | The full public surface: constants, the `Rc<dyn Fn>` callback aliases, the traits (`AttackRules`, `EquipRules`, `PoseTarget`, `State`, `ArmPose`, `ArmDraw`, `ItemDraw`) and value types (`ClipRequest`, `ClipSound`, `ClipInfo`, `ClipEvent`, `ClipQuery`, `Clip`, `Moment`, `ArmOverlays`, `ArmTexture`, `Flames`, `ArmStates`). Delegates forward to `client::api::{api_registry, api_v3}`. |
| `punchy.client.api.*` (84 files) | `src/client/api/` (84 modules) | The registry core (`Reg`/`Kind` with busy-guard, budget and `catch_unwind` → drop semantics), the 60 named registries, the engine facade + Minecraft bridge, facts adapters over the snapshot, moments/conditions/gates/hooks, clip extras/expr/asks/events/rules, mix-pack file merging, pack options/variables, selectors and rule kinds. |
| `punchy.compat.*` (33) | `src/compat/` (12 files) | 11 classes ported (below); 22 n/a with reasons (below). Registrations dispatch through `known_mods::set_registrar`, installed by the glue. |
| `punchy.platform.*` + Fabric entry | `src/platform/` | No Fabric remains: service traits + Horizon implementations (`FabricPlatformHelper` carries the mod data dir + the host's loaded-mod set; `service_registry::install` is called by the glue once). |
| `punchy.client.command.*` | `src/client/command/` | The full `/punchy` tree (`debugposition`, `pos`, `rot`, `scale`) as a pure dispatch over an explicit debug state; the glue routes subcommands through it and renders feedback via the mod lang table. The bare `/punchy` keeps the Stage 2 debug dump. |
| `punchy.client.debug.*` | `src/client/debug/` | `PunchyDebugState` + the tuning JSON import/export as pure build/apply functions. |
| `punchy.client.input.*` | `src/client/input/` | The 14-key tuning catalogue + keybind resolution as data/logic. The two bindable keys (inspect I, open-menu F8) are real host keybinds since Stage 5; pack triggerables and the tuning keys cannot register as host keys — that is a host boundary, recorded here. |
| Lifecycle (`PunchyClient`) | `src/client/punchy_client.rs` + glue | `init()` performs the host-independent registrations (including the Moments sound hook) and returns the ordered registration list; the glue calls it once on the first tick. |

Consumers, honestly: Java's API assumes a Java mod ecosystem.
Here the surface is faithful and fully functional in-process —
the registry, routes, asks, moments and bridge all run — and the
consumers that exist in this client are the ones the glue wires:
packs (clip files, tuning, sound routes via clip JSON), the compat
entries, and any future native mod linked against the crate. There
is no second Punchy-API consumer mod in this client today.

## Deferral closure table

| Deferred item (from) | Outcome |
|---|---|
| `ItemAsks.offArmVisible` (Stage 4a) | **Wired.** `PunchyEngine::sync_boat_config` refreshes `boat.off_arm_visible` from `item_asks::off_arm_visible(snapshot, config)` every tick, both call sites. |
| ClipExtras not carried on clips (Stages 3/4a) | **Wired.** `AnimationClip` carries `extras: Option<Rc<ClipExtras>>`; both loaders set it (`clip_extras::read` + the `loading()` scope), and `ClipExtras::of` prefers the stored extras. |
| Boat oar in-hand path (Stage 4a) | **Wired.** `BoatDriver::play` installs the rest clip's oar extras via `Oar::to_setup()` → `OarGrip::setup(...)`, and the stroke clip's extras `blend_in` replaces the 0.3 s default when finite. Covered by `tests/stage7_api.rs`. |
| PoseHandler ClipExtras (`p32$blendIn`, `p32$apiSpeed`) (Stage 3) | **Wired.** `start_clip` fills an unset next blend-in/easing from the clip's extras (easing 1→Back, 2→StrongOutBack, else Smooth). `tick` applies the API speed path on the gated layers — handlers carry layer names (`action` / `overlay` / `third_person`, set by their managers) — extras speed + `clip_asks::speed_factor`, `following()` → `follow_speed`, excluded for equip/fixed/consume clips as in Java. |
| Mix-pack file merging, incl. packs without `player.animation.json` (Stage 1) | **Wired.** `mc_clip_files` discovery/collection/merge + the crate-level `merge_clip_files` / `merged_flat_clips`; discovery is by folder listing, so a pack with no `player.animation.json` still contributes its other clips (tested). In-game activation stays limited by the host: no pack-enumeration/reload hook reaches a native mod's clip files yet, so the glue supplies `ClipFile`s — the seam is the crate function, documented in `lib.rs`. |
| Bedrock item manager sound-scan entry point (Stage 3) | **Wired at the manager/system level.** `BedrockItemAnimationManager::update_sound_effects` mirrors Java's per-arm `SOUND_CLIPS`/`SOUND_TIMES` scan (clip change → reset + time-0 sounds; forward scan between last and current time; wrap restarts at 0), playing through the FP manager's untracked queue; `BedrockItemSystem::update_sound_effects` is the entry point. The bedrock system itself is not yet driven in-game (the Stage 3 render boundary), and the bundled punchycake animations declare no `sound_effects`, so the scan is inert on shipped content. |
| API sound routes (Stage 6) | **Wired.** `clip_sounds::decide_for_clip` runs the Java route loop over the `SOUND_ROUTES` registry (veto via `ClipSound::none()`, rename via a non-blank event id, volume/pitch factors multiply and clamp); the FP manager's `push_sound` now passes the current clip name. Tested end-to-end (register → rename/veto → remove → `punchy/` refusal). |
| ClipSounds moment bindings (Stage 6) | **Wired.** `clip_sounds::play_binding` + `install_moments_sound_hook`, installed by `punchy_client::init()` (pitch roll uses the deterministic 0.0 midpoint — the binding call has no access to the manager's RNG). |
| ArmClipPulses glow/Moments tracker (Stage 3) | **Wired.** The Java-shaped static tracker (clip/playback/window/serial/frame/drawn, hand-suffix name matching, once-per-serial per emitter, Moments consulted first) lives beside the channel-map struct in `client/glow/arm_clip_pulses.rs`; `PunchyAnimationManager::update_sound_effects` ticks it at its head and ends the API engine tick, as Java's does. |
| `ArmHandoff.install()` (Stage 4a) | **Wired, with the boundary stated.** The driver's handoff is shared state (`Rc<RefCell<ArmHandoff>>`); `BoatDriver::new` registers the built-in arm pose over it. The callback applies the handoff's transition blending — the part of Java's callback that needs no view data. The oar-pose inputs (holds / the rig's oar matrix) are computed from render-time view data the tick-owned driver does not hold; that remains the Stage 4b boundary. |
| `PaddleView` view→pose seam (Stage 4a) | **Wired.** The local identity seam now delegates to `client::api::arm_poses::view_to_pose` (dest = model_view⁻¹ · view). |
| Expr new-name seam (Stage 1/2) | **Wired.** `AnimationExpression::compile` first tries `expr::compile_keyframe`; programs using the new reader names are stored beside the placeholder tree and `evaluate` delegates to `expr::run`. The original parser is unchanged for old-name expressions. |
| `world_trigger_memo::forget` on reload (Stage 2) | **Wired.** `display_caches::reloaded` now forgets the trigger memo beside the keyframe channels. |
| Platform/entry glue in final form (Stages 1–6) | **Wired.** First tick: `punchy_client::init()`, `service_registry::install` (data dir + host loaded-mod set), presence feeds (`compat::installed_mods::set_present`, `known_mods::set_loaded_mods`), the compat registrar + `known_mods::register()`, and the gates facts provider. Per tick: bridge feed/drain (`api_bridge_sync` / `api_bridge_drain`), Moments game facts over the live snapshot, condition facts from the snapshot's live fields. Bridge `PlaySound` actions play through the Stage 6 path; bridge clip/input actions are drained and logged — the engine's intent arbitration has no external-request entry point, so they are not applied (the bridge's own layer state still tracks them for API readers). |
| Font-set selection in the menu (Stage 5) | **Still blocked** — the host HUD overlay path exposes no font-set selection; the menu renders in the host font. Unchanged from Stage 5. |
| Stage 4b render-pose hook (Stage 4a) | **Still blocked** — applying third-person poses, boat/minecart/entity posing and mining/attack event surfaces needs the host render-pose hook; spec in `STAGE4_NOTES.md` (12 mixins). |
| Bedrock-item custom geometry submission (Stage 3) | **Still blocked** — geometry computes but no host hook accepts its submission in-game. Same frozen render boundary as Stage 4b. |
| In-game visual/audible verification (all stages) | **Owed** — cannot be done from this VM (no Android SDK; APKs build via GitHub Actions and the user tests on-device). |

## Compat verdicts (33 classes: 11 ported, 22 n/a)

Ported: `InstalledMods`, `OptionalClasses`, `Recent`,
`BrushHands`, `CameraHands`, `InvisibleArms`, `CrawlCompat`,
`CreateBacktankArm`, `CreateExtendoGrip`, `EmfEtfCemCompat`
(CEM is built into this client), `SpatialGuiCompat` (the
`spatial_gui` native mod exists here; gated on
`enable_mod && spatial_gui_compat`). Registrations dispatch
through the glue-installed `known_mods` registrar
(`punchy/camera`, `punchy/invisibility`, `punchy/brush`,
`punchy/create_backtank`, `punchy/create_extendo_grip`); the two
presence sets mirror Java's split (`compat::installed_mods` vs
`known_mods` loaded set).

N/A, each because the target does not exist in this client or the
class's core behaviour is Java reflection with no counterpart
surface here: `AccessoriesHands` (Accessories absent, reflective
capability/renderer access), `BetterCombatCompat` (BetterCombat
absent, reflective), `CarryOnHands` (CarryOn absent, reflective),
`CuriosHands` (Curios absent, reflective), `EmfHands` (EMF is
in-client here; no pause-condition registry to register into),
`EpicFightHands` (Epic Fight absent, reflective),
`EssentialHands` (Essential absent, reflective),
`FirstPersonModelCompat` (mod absent; its state machine only runs
when that mod renders the body), `InteractiveStuffCompat` and
`InteractiveStuffHands` (Interactive Stuff absent, reflective
script/renderer bridge), `IrisShaderPackCompat` (no Iris;
Horizon's shader packs are the replacement surface),
`MowziesMobsHands` (Mowzie's Mobs absent, reflective),
`PlayerAnimationLibraryHands` (library absent, reflective),
`PlayerAnimatorHands` (PlayerAnimator absent, reflective),
`PrometheusFlames` (Prometheus/Soul Fire'd absent, reflective
`FireTyped` API), `Reflect` (the reflection utility itself — it is
what pushes its dependents to n/a), `SimpleBedrockModelHands`
(mod absent, reflective), `SkinLayersCompat` (a `skins_3d` mod
exists, but the class reflects into dev.tr7zw accessor classes to
inject sleeve meshes into the Java player model — no equivalent
surface), `SpellEngineCompat` (Spell Engine absent, reflective
config rewrite), `SwordBlockingMechanicsCompat` (mod absent; its
Punchy-side state is fed only by its n/a mixins),
`entityculling/EntityCullingCompat` (EntityCulling absent,
reflective), `iris/IrisItemLightProviderCompat` (an Iris-side
interface; nothing here can implement or consume it).

## Final port summary — all 591 Java files

Per-package coverage (Java file counts; every file is ported or
adapted unless marked n/a):

| Package | Files | Outcome |
|---|---:|---|
| `punchy` (root) | 1 | ported |
| `punchy.api` | 1 | ported (Stage 7) |
| `punchy.client` | 1 | ported (Stage 7 entry) |
| `punchy.access` | 1 | ported |
| `punchy.client.animation` | 13 | ported |
| `punchy.client.animation.data` | 5 | ported |
| `punchy.client.animation.io` | 2 | ported |
| `punchy.client.api` | 84 | ported (Stage 7; `clip_sounds`/`mc_clip_sounds` landed in Stage 6) |
| `punchy.client.bedrockitems` | 14 | ported (geometry submission blocked, see below) |
| `punchy.client.boat` | 11 | ported |
| `punchy.client.command` | 2 | ported (Stage 7 completes the tree) |
| `punchy.client.config` | 5 | ported |
| `punchy.client.debug` | 2 | ported (Stage 7) |
| `punchy.client.fixes` | 13 | ported |
| `punchy.client.glow` | 9 | ported |
| `punchy.client.gui` | 5 | ported |
| `punchy.client.input` | 2 | ported (Stage 7; bindable subset on host keybinds) |
| `punchy.client.menu.api` | 21 | ported |
| `punchy.client.menu.core` | 24 | ported |
| `punchy.client.menu.core.motion` | 6 | ported |
| `punchy.client.menu.core.showcase` | 18 | ported |
| `punchy.client.menu.core.ui` | 44 | ported |
| `punchy.client.menu.mc` | 21 | ported (adapted to the host HUD overlay) |
| `punchy.client.menu.punchy` | 46 | ported |
| `punchy.client.model` | 7 | ported |
| `punchy.client.modelparts` | 10 | ported |
| `punchy.client.render` | 45 | ported (pose application bounded by Stage 4b) |
| `punchy.client.renderer.layer` | 4 | ported |
| `punchy.client.replay` | 9 | ported (logic; driving awaits Stage 4b) |
| `punchy.client.state` | 46 | ported |
| `punchy.client.tuning` | 17 | ported |
| `punchy.compat` | 33 | 11 ported, 22 n/a (above) |
| `punchy.config` | 3 | ported |
| `punchy.fabric` | 2 | adapted — entry/platform replaced by the native-mod lifecycle (no Fabric in this host) |
| `punchy.mixin.client` + accessor | 59 | 34 land on existing host hooks, 13 Java-only n/a, 12 blocked on the Stage 4b render-pose hook |
| `punchy.platform` | 5 | ported (Stage 7) |
| **Total** | **591** | |

Assets: 84 of the 96 non-Java files ship byte-identical (merged
`sounds.json` with 22 event keys + 22 OGGs in the bundled pack);
the rest were merged, replaced by host facilities, or not shipped,
per `~/workspace/punchy-port/ASSETS.md`.

Verification at the close of Stage 7: the mod crate's test suite
passes in full (Stages 1–6 suites plus the 5 Stage 7 tests:
registry/routes, mix-pack merge, ClipExtras oar + blend-in,
command surface, Expr seam); `cargo fmt --check` is clean;
`cargo check -p horizon-client` shows zero diagnostics mentioning
punchy (the one pre-existing `options.rs` Android-gated error is
unrelated and predates the port).

### What remains blocked, and on what

1. **Stage 4b host render-pose hook** (12 mixins) — third-person
   pose application, boat/minecart/entity posing, mining/attack
   event surfaces. A small client-side change, spec in
   `STAGE4_NOTES.md`; everything upstream of it (TP manager, boat
   driver, replay logic, frame pose storage) is live.
2. **Bedrock-item custom geometry submission** — no host hook
   accepts the computed geometry in-game (same render boundary).
3. **Font-set selection** in the menu's HUD overlay path — the
   host exposes no font-set choice there.
4. **Mix-pack in-game activation** — merge logic is wired and
   tested; the host has no pack-enumeration/reload hook for a
   native mod's clip files, so packs cannot yet feed it live.
5. **In-game visual/audible verification** of every stage — owed
   to on-device testing; not possible from this VM.

## Addendum — APK build fix: amalgamated engine module

The port as committed could not build into an APK: the `runtime`
support module in `mixins/punchy/horizon-mixin.toml` named
`src/lib.rs` as its source, but support modules must be
self-contained single files (the build's E_MODULE: "support modules
must be self-contained; external mod/path/include sources are
unsupported"), and `src/lib.rs` is the root of the 556-file tree.
Every sibling mod uses one self-contained file per module; the engine
keeps its many-file tree (it mirrors the Java packages, and
`cargo test` runs against it), so the tree is now amalgamated at
build time instead:

- `tools/amalgamate.py` (stdlib-only Python) starts at
  `mixins/punchy/src/lib.rs` and recursively replaces every external
  `mod name;` (including the two `#[path]` declarations in
  `platform/platform/mod.rs`) with a nested `pub mod name { ... }`
  block holding the child file's transformed contents, emitting
  `mixins/punchy/punchy_engine.rs` (55,960 lines from the tree's
  55,397). The script fails loudly on anything it cannot inline
  (unresolvable/ambiguous module files, unparsable `#[path]`,
  `include!`, `#[macro_export]`); none occur in the tree.
- Transforms per file, applied with a small Rust lexer so string and
  char literals are never touched (comments are rewritten, so doc
  paths stay accurate): leading `//!`/`/*!` inner doc comments become
  `//`/`/*` (illegal inside a `mod` block); `crate::` at a path
  position becomes `crate::game::punchy::` (the engine's mount point
  in `crates/horizon-client/src/game.rs`; every `crate::` in the
  tree is a self-reference, so the rewrite is total — 609 sites);
  a bare `use` whose first segment is a crate-root module name
  (`api`/`client`/`compat`/`config`/`platform`) is made absolute the
  same way (only `lib.rs` used that form). `super::`/`self::` paths
  are untouched: the inline nesting mirrors the file tree, so their
  meaning is unchanged.
- `horizon-mixin.toml`: the `runtime` module's `source` is now
  `punchy_engine.rs` (id/name/file unchanged). `Cargo.toml`'s `[lib]`
  still points at `src/lib.rs`; the generated file is a build
  artifact — regenerate it, never edit it by hand.

Verification (2026-12-07): the generator inlines 556 files / 555
declarations; the output contains no external `mod ...;`, no `//!`,
no `#[path`, no `include!`, and no `crate::` that is not
`crate::game::punchy::` (the only `mod ...;` grep hits are the word
"mod" in comment prose). `rustfmt --edition 2024` parses it cleanly.
An independent chunk check confirms every source file's
non-declaration content appears verbatim (post-transform) in the
output. Strongest check: the generated file was compiled standalone
in a stub crate that mounts it at `crate::game::punchy` — full
name resolution and type checking pass with no errors. `cargo test`
against the canonical tree still passes 44/44. The horizon-mixins /
`cargo horizon-mod` checker itself is not runnable on this VM (no
SDK, no binary), so the E_MODULE gate itself is only re-testable in
the Actions build.

Semantic risks reviewed: no `#[macro_export]` and no `macro_rules!`
cross-file use (the three `macro_rules!` in the tree are
function-local), no glob re-exports, no `include!`/`file!()`/
`module_path!()`/`env!` (nothing observes its own location), no
`::crate` absolute self-paths, and no `super::` in `lib.rs` (whose
content changes parent when mounted). The one intentional behaviour
difference of the mount: `pub(crate)` items now mean pub within
`horizon_client` rather than within the standalone crate — the glue
already reaches the engine through `crate::game::punchy::...`, and
the stub compile confirms every cross-module reference still
resolves. The other bundle sources (`runtime.rs` glue module and all
eleven injection helpers) were scanned for the same class of
problem: all are single self-contained files with no file
attributes, no shebang and no external module declarations.
