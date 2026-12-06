# Punchy port — Stage 5 notes (config model + tuning + the full menu UI)

Stage 5 ports the config model, the tuning system and the menu, and
wires the config into every place Stages 2–4a substituted a Java
default. Everything below is in the working tree, uncommitted, on
`claude/spatial-gui-inventory-fix`.

## Java → Rust correspondence

The module tree mirrors the Java packages (PORT_MAP.md mapping):

| Java | Rust |
|---|---|
| `punchy/config/` (3 files) | `mixins/punchy/src/config/` — `punchy_config.rs` (`PunchyConfig`), `punchy_tuning_config.rs` (`TuningData`), `mix_pack_clip.rs` |
| `punchy/client/config/` (5) | `src/client/config/` — profile manager, menu bridge, mod-menu entry, config screen state, legacy (fallback) screen |
| `punchy/client/tuning/` (17) | `src/client/tuning/` (17 + the workbench screen's 3 inner-class files under `tuning_workbench_screen/`) |
| `punchy/client/menu/api/` (21) | `src/client/menu/api/` (21) |
| `punchy/client/menu/core/` (24) + `core/ui/` (44) + `core/motion/` (6) + `core/showcase/` (18) | `src/client/menu/core/`, `…/core/ui/`, `…/core/motion/`, `…/core/showcase/` |
| `punchy/client/menu/punchy/` (46) | `src/client/menu/punchy/` (46) — incl. `setting.rs`/`punchy_settings.rs`, the full settings table |
| `punchy/client/menu/mc/` (21) | `src/client/menu/mc/` (21) — host-side adapters/models the glue drives |
| `punchy/client/gui/` (5) | `src/client/gui/` (5) |

The settings table (`punchy_settings::all_settings`, 41 rows) was
extracted mechanically from `PunchySettings.java`: every row's id,
field, tab, section, kind, inverted flag, slider range/step/format
and the title/description lang keys **and Java's own fallback
strings** match the Java definitions (title keys are
`punchy.config.option.*`, desc keys a mix of
`punchy.config.option.*.tooltip` and `punchy.menu.row.*.desc`).
Counts per tab: Pinned 1, General 6, Movement 11, Effects 9,
World 7, Compat 7; 10 rows are Java's `inverted(...)` toggles.

## Config parity (option → default → persisted key)

Persisted keys are the Java field names in `punchy_config.json`
(Gson shape; nulls omitted). Defaults are `PunchyConfig.Data`'s
field initializers **as Gson sees them** — the `Data()` constructor
runs under Gson and turns the three compat flags on.

| Persisted key | Default | Notes |
|---|---|---|
| `renderArmorArmsFP` | true | |
| `interactiveStuffCompat` | true | declared `false`; constructor sets it |
| `spatialGuiCompat` | true | |
| `bettercombatCompat` | true | declared `false`; constructor sets it |
| `swordBlockingCompat` | true | declared `false`; constructor sets it |
| `animationSpeed` | 5.5 | clamped 0.5–7.0 on normalize |
| `enableMod` | true | |
| `enableTuning` | false | |
| `disableResourcePackModelParts` | false | |
| `disableArmPhysics` | false | |
| `disableNativeItemPhysics` | false | |
| `disableBoatMinecartRaftModels` | false | |
| `disablePistonModels` | false | |
| `disableChestModels` | false | |
| `disableEnchantingTableModels` | false | |
| `disableBoatFirstPersonAnimations` | false | |
| `disableEnhancedFireArmEffects` | false | |
| `enableCrawlAnimation` | true | |
| `enableClimbAnimation` | true | |
| `enableSwimAnimation` | true | |
| `enableElytraFlightAnimation` | true | |
| `enableCameraAnimations` | true | |
| `disableNewKeyframeMoves` | **true** | the one `disable*` that defaults on |
| `enableCustomWalk` | true | |
| `enableSprintArmSwing` | true | |
| `enableFallArmAnimation` | true | |
| `sprintArmSwingIntensity` | 1.0 | clamped −1–1 |
| `sprintArmSwingSpeed` | 0.0 | clamped −1–1 |
| `enableFreezeShake` | true | alternate key `disableFreezeShake` loads inverted |
| `enableFreezeArmOverlay` | true | alternate key `disableFreezeArmOverlay` loads inverted |
| `enableMud` | true | |
| `enableSweat` | true | no menu row (Java's own `unbound()` map marks its getter dead) |
| `enableBurn` | true | |
| `enableParticles` | true | |
| `enableModelPartsGlow` | true | |
| `enableBlurGlowAtDark` | true | |
| `firstPersonModelHideEnabled` | true | |
| `firstPersonModelHidePitch` | 60.0 | clamped 0–90; >85 = never hide |
| `itemBlacklist` | [] | matching: trimmed/lowercased, trailing `:` stripped; entry with `:` matches the full id, without matches the namespace; `*`/`?` are glob |
| `blacklistApplyDualHanded` | {} | per-entry dual-handed flags |
| `animationPackSelections` | {} | Mix page data |
| `animationPackTypeSelections` | {} | Mix page data |
| `mixSpecificForceOverride` | {} | Mix page data |
| `inspectVolume` | unset | effective: unset/non-finite → 1.0, else clamped 0–1; sanitize on load keeps finite values < 0.999 |
| `showEmptyOffhand` | unset | only `true` survives a load; effective default false |
| `builtInModSupport` | unset | only `false` survives a load; effective default true |
| `birthdayAnimations` | unset | only `true` survives; effective default false |
| `compatDefaults` | unset | tri-state, no row |
| `apiDisabledIds` | unset | Compat page's per-API-mod rows edit it |

Parity is asserted by `tests/stage5_config_menu.rs`
(`config_defaults_match_java` enumerates every row above;
`config_json_round_trip` covers save → load → identical for the
defaults and a fully populated config, plus the alternate freeze
keys).

The tuning model (`punchy_tuning.json`) covers Java's full `Data`
shape: `item` group map, `default_animations` entries (all named
fields + raw `when/unless/sound/speed/hold/cooldown/priority`
slots in `extra`), `armMesh`, `globalItem`, `globalArm`,
`emptyHand`, `spatialGuiCompat`, the five proxy maps,
`itemSpecific`, `customGroups`. Stage 5 also gave it the missing
serializer: `TuningData::to_json` is the exact inverse of its
parser (the tuning profile manager's stub serializer now rides
it). The shipped template parses to 23 item groups, 46
item-specific entries, 13 default animations, 5 custom groups
(asserted in tests, with a stable parse → save → parse
round-trip).

## Substituted defaults that became real config reads

- **Animation speed** — `PunchyAnimationManager`'s
  `ANIMATION_SPEED_DEFAULT` (5.5) is now only the pre-config
  value: `PunchyEngine::apply_config` calls
  `set_animation_speed(config.animation_speed)`; everything
  downstream already read the manager's field.
- **Boat/config flags** — `BoatDriver::config_mod_enabled` /
  `config_boat_animations_disabled` are set from
  `enableMod` / `disableBoatFirstPersonAnimations || !enableMod`
  in `apply_config`; the per-hand `config_hand_blacklisted` is
  recomputed every tick from the snapshot's item ids through
  `PunchyConfig::is_hand_blacklisted` (which honours the
  blacklist's namespace/glob matching and the dual-handed map).
- **Tuning-fed resolver paths** — `EngineCtx` now carries
  `tuning: Option<&TuningData>`; `custom_animation_resolver`
  gained the tuning step in Java's position (forced type →
  **tuning custom clip for the hand's item** → type fallback
  table → handed literal), and the inspect/triggerable machines
  pass the hand's item id in. `peek_custom_clip`/`has_custom_clip`
  consult tuning the same way.
- **ViewedClips tuning path** — `replay/viewed_clips::custom()`
  is live: it resolves `TuningData::custom_clip` by name in the
  registry; `attack`/`equip`/`use_clip`/`release` take the tuning
  data, and `consume` builds its start/loop/end sequence from a
  tuning entry when one names them. `ReplayHands::set_tuning`
  (called from `apply_config`) feeds `ViewedHands`.
- **Triggerable definitions** —
  `triggerable_keybinds::find_triggerable_in` searches the
  built-ins, then the tuning entries authored with
  `trigger_on_input` (key/id names the definition, `animation`
  names the clip, `keep_looping: "true"` = sustained).
- **Per-item custom clips / dual-wield / equip options** — the
  resolver paths above read the tuning `item`/`itemSpecific`
  maps and entry fields; the config's mix maps
  (`animationPackSelections`, `animationPackTypeSelections`,
  `mixSpecificForceOverride`) are the Mix page's data, read
  through `client::tuning::menu_bridge_mix`.
- **Glue** — `runtime.rs` loads the pair once
  (`native_setting(ID, "punchy_config.json")`, else defaults; the
  tuning from the saved `punchy_tuning.json`, else the bundled
  template staged as `data/tuning_template.json`) into the
  crate's config store (`punchy::set_config`), which applies it
  to the engine; `ensure_engine` applies a config loaded before
  the engine existed. Every settings/menu save persists through
  `native_set_setting` and re-applies.

## UI facilities used, and host-forced differences

Built on the host facilities the sibling bundle mods use — no new
UI stack:

- **Options > Mods settings rows** (`native_settings` /
  `native_settings_click` injections, new `settings.rs` /
  `click.rs` glue): the fallback entry point, exactly Java's
  LegacyConfigScreen role. Layout: Open-Menu row, five tab rows,
  then the current tab's rows from the settings table (pinned
  enable row leading General). All labels resolve through the
  mod's lang file (`data/en_us.json` staged like the other data
  files, parsed into the menu's `MapLang`); values use
  `punchy.menu.value.on/off` and the slider formats.
- **The menu overlay** (`native_hud` injection, new `hud.rs`):
  drawn with `native_fill` / `native_text` over `HudBatch` — the
  Hold My Items overlay pattern (fixed panel, header, tab strip,
  rows, close box, one shared layout for draw and hit-test).
  Input arrives through the existing `native_key` hook: mouse
  buttons reach it by name (`key.mouse.left`) via the host's
  mouse forwarding, and escape/tab/arrows/enter drive it from the
  keyboard. The pages/rows it shows are the menu model's
  settings pages (the full `MenuModel` — tabs, sections, search —
  is built by `MenuRegistry::with_punchy` and covered by tests).
- **Per-mod keybinds**: the host *does* support them — declared
  in the `NativeMod` entry's `keys` (list.rs now declares
  `inspect` = `key.punchy.inspect`, default `key.keyboard.i`, and
  `open_menu` = `key.punchy.open_config`, default
  `key.keyboard.f8` — Java's GLFW defaults), rebound by the
  player in Options > Mods, read at the key hook through
  `native_mod_key`. This **replaces Stage 3's bare-`i` matching**
  (Stage 3's "no per-mod keybind registration" finding was about
  the key hook alone; the binding table lives in the mods
  settings, as Hold My Items' inspect/overlay keys show).

Differences the host forced:

- **Fonts**: the two font-provider JSONs (`menu_body`,
  `menu_title`) are Minecraft font definitions — and the
  client's font system (horizon-client-render's `font.rs`) does
  implement the same provider model (`space`, `bitmap`,
  `reference` to `minecraft:include/default` / `unifont`), so the
  format is *not* inexpressible in the client. But the bundle
  HUD path draws text only through `HudBatch` with the game's
  default font atlas — there is no per-draw font selection at
  the `native_hud` hook — so the menu renders in the host's
  default font. The bitmap sheets and font JSONs ship as assets
  unchanged; if a future hook lets a mod screen pick a font set,
  `punchy:menu_body` / `punchy:menu_title` are directly usable.
- **Slider stepping on the settings page** is one-directional
  (a settings button carries no click position; it steps by the
  row's step and wraps) — the overlay's mouse path steps both
  ways (left third of a row steps down), like the sibling
  overlay.
- **The FPM angle slider's format**: Java uses
  `labelAbove(85, "Never", INTEGER)`; the port's `Format` gained
  the `Integer` variant but not the above-threshold label, so
  values above 85 show as numbers, not "Never".
- **`Setting.child`** (Java marks the FPM angle row a child of
  FPM hide) is not modelled in the fallback rows; the row is a
  normal Compat row.
- **Pack-defined triggerables can't register keybinds**: the
  host's binding table is declared statically in the `NativeMod`
  entry, so a tuning entry's triggerable resolves fully (engine
  side) but has no bindable key of its own; only the built-in
  inspect key is bindable. Java registers key mappings
  dynamically per entry.
- The menu overlay is a HUD-layer panel (the sibling mods'
  surface), not a `Screen`: it does not pause the game or take
  the screen stack the way Java's `MenuScreen` does. The
  menu-size / reduce-motion / pause / interface-sounds rows of
  Java's menu page are shell preferences in the port
  (`core/ui/shell_prefs`), not config fields — as in Java they
  are not in `PunchyConfig`.

## Verification

- `cargo test` in `native-mods/punchy`: **32 passed** — the 24
  from Stages 1–4a plus 8 new in `tests/stage5_config_menu.rs`
  (config default parity, config JSON round-trip, tuning parse
  from the shipped template + round-trip, settings-table parity,
  menu model construction + search, settings labels/clicks,
  engine/resolver wiring, viewed-clips tuning path).
- `cargo fmt` clean in the mod; the glue files parse (they
  compile only under the native-mod build, like the sibling
  mods').
- `cargo check -p horizon-client` (CARGO_BUILD_JOBS=1): zero
  diagnostics mentioning punchy; the known pre-existing
  `options.rs` `draw_wardrobe_preview` desktop error remains, as
  in every stage.

## Deferred / remaining

- In-game visual verification of the menu overlay and settings
  page (needs an APK run; the overlay's draw/hit-test share one
  layout but have not been clicked through on a device).
- The tuning *editor* screens (workbench, hand editor) are
  ported as models/data (`client/tuning/`, `core/ui/hand_editor_*`,
  `mc/hand_editor_screen`) but are not wired to an in-game screen
  — same HUD-surface limit as the main menu; their keybinds are
  data (the host has no dynamic keybind registration, above).
- Mix-pack *application* beyond the selection maps: packs that
  ship their own animation files merge at the pack layer
  (Stage 7 API/compat territory); the config side (selections,
  type selections, force-overrides) is complete and persisted.
- Stage 4b (third-person pose application) remains blocked on
  the host render-pose hook, unchanged by this stage.
- Sound *playback* for inspect/triggerable remains Stage 6;
  `inspectVolume` is now a real config value the playback will
  read.
