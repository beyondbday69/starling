# Mod Menu for Starling (Rust port)

Port of [Mod Menu](https://github.com/TerraformersMC/ModMenu) by TerraformersMC (MIT) to a Horizon / Starling native mod.

A **Mods** button on the title screen and the pause menu opens a list of the installed mods: search (name, id, description, authors, badge words), A-Z / Z-A / has-update sorting, the library filter (hidden / with config / shown), parent and child mods, badges, and a details pane (version, authors, problem, description). Options live in `config/modmenu.json` with the Java mod's names and defaults.

## Layout
- `modmenu-core/`: the logic (search scoring, list rows, counts, layout, config). 32 tests. `cargo test` inside it.
- `mixins/modmenu/`: the bundle. `horizon-mixin.toml`, `runtime.rs` (the screen, behind a `Host` trait the game implements), the hook helpers, and `core.rs` (generated: `python3 tools/flatten_core.py`).
- `lang/en_us.json`: the lang keys (`modmenu.*`, from the Java mod's file).
- `horizon-native.json`: `"hooks": 326`, no pin: it uses only Horizon's hook points (`native_screen_render_post`, the screen mouse/wheel/key/char `_pre` hooks, `native_mods`), no edit of the game's functions.

## Status
- Compile-checked and flow-tested (open, search, select, close) against a stub of `Game`, with the real flattened code. Not built against Starling or run in game.
- Differences from the Java mod: the button sits top left (the title screen's own button layout is not reachable from a hook); no mod icons; no Configure/Website/Issues buttons (Starling has no hook to open a mod's settings page or a link from a mod, and no source for the links); no update checker; no mod API (`ModMenuApi`); no QuickText; list rows are not pixel-scrolled (two rows a notch); strings go through `translate(key, English)`.
- Mods listed: the game's own record of installed mods (`settings.mods.installed`), else the files in `horizon-native-mods/` and `horizon-mods/`; plus a Minecraft row.
