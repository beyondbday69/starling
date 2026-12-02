# Jacaranda for Starling

Rust port of Jacaranda 1.0.7 for Fabric/Minecraft 26.3, credited to Tixul and Godku in the original mod metadata. The source archive is used with the owner's permission and kept out of the port tree.

The implementation lives in [`crates/horizon-client/src/game/jacaranda/`](../../crates/horizon-client/src/game/jacaranda/). This directory holds the canonical `jacaranda` asset namespace; the client embeds it directly, so there is no second copy to synchronize. Player and server resource packs may override those assets normally.

The Starling rule adapter reads item tags, stack enchantments, and armor trims. The CPU particle core emits simulated billboards and vanilla particle requests, and projects colored lights onto exposed block surfaces. Built-in particles use `sheet.png` for painted blending and `sheet_light.png` for premultiplied additive blending; both resolve through the active resource stack.

The CPU effects core builds cutout and solid-shell outlines, glow, halos, attached glyphs, swing trails, and trail particles. Model capture keeps body, pack outline, and silhouette geometry distinct. Retained effects reuse geometry across draws, and workers rebuild against snapshots of the silhouette atlas without mutating render state. The unused Fabric `ItemFx` helpers `shiftedCopy`, `grownCopy`, `emitGrid`, and `emitGrown` have no live callers and are not carried over.

The renderer half lives in [`gfx/jacaranda`](../../crates/horizon-client-render/src/gfx/jacaranda/) and in `game/jacaranda/mc/`:

- `gfx/jacaranda`: one vertex format for every pass, a draw list per material, image identities that survive a frame, retained vertex buffers for geometry reused across frames, and the four shaders below. World draws sort by stage; the HUD's item runs join the item's own depth pass.
- `mc/state`: the run's configuration, resolver, retained effects, clock and particle simulation.
- `mc/batch`: the effect sink (`FxSink`) as renderer draws, one group per material, image, filter and light.
- `mc/images`: the silhouette atlas upload, the built-in particle sheets, rasterized halos, trail masks and tinted glints.
- `mc/materials` (`Materials`), `mc/glints` (`Glints`), `mc/item_hook` (`ItemHook`, with `GuiOutlines`' flat outline and `SpecialHook`'s special-model quads, which `ItemRenderState::submit` already turns into item quads), `mc/armor` (`ArmorHook`'s skin): the material each pass draws with, the glint's scroll transform, an item's look and effect passes, and the alpha a worn armour piece shares between its textures.
- `mc/light_pass`, `mc/lights`, `mc/attack`, `mc/vanilla_particles`, `mc/world_pass`: the projected colored-light passes, the light a style sheds, the swing and hit triggers, the game's own particle engine, and where in the frame an item is drawn.

The four WGSL shaders under [`assets/jacaranda/shaders/core/`](assets/jacaranda/shaders/core/) are the ones `gfx/jacaranda/pipeline.rs` includes: `effect` (body, outline, edge, glow, particles, projected light), `glint`, `gui_outline` and `shimmer`.

The screen lives in `game/jacaranda/core/ui/`: `theme`, `paint`, `gfx` (`Gfx`) and `platform` (`Platform`) below `ui` (`Ui`'s input, layers, scrolling and widgets), `form` (a card of labelled rows), `popups` (colour, gradient, confirmation, text entry and pickers), `add_popup` (one item, a kind, or a group), `preview`/`preview_pane`, then the pages `list_pane`, `effects_page`, `trims_page`, `settings_page` and the `JacarandaApp` that runs them. Editing a row copies a shared look into the row's own, and every change marks the config unsaved until Save hands it back through `Platform::apply`.

`key.jacaranda.open` is registered in Options > Controls under `key.category.jacaranda.main`, and the mod is listed in Options > Mods.

The screen's engine half is `game/jacaranda/mc/ui/`:

- `gfx`: `GfxImpl`, the portable page drawn on the game's HUD batch — fills, gradients, the mod's body and title fonts, sprite and item icons, alphabets' glyphs, particle chips, halos rasterised from their own key, clips and the panes' offsets.
- `platform`: `PlatformImpl`, what the screen asks the game. The app owns it, so it holds what it reads (the item registry, the language's names, the mods list, a clipboard handle) instead of borrowing the game; a saved configuration and a close wait in cells the game takes after the frame.
- `preview_state`: the pane's item. `PreviewState.of` decides its size, context and turn; the item's own model is posed by the pane's yaw and pitch and drawn as the GUI's 3D quads with its foil on the glint pass. Minecraft's picture-in-picture renderer and `PreviewWorld` have no counterpart here: the item and its effects are the ones the GUI item pass draws, so a second particle world would only duplicate them.
- `screen`: `JacarandaScreen`, the app, its clock, its input mapping and the screen it returns to.

The screen opens on `key.jacaranda.open` from the world, and from Options > Mods > Jacaranda > Open; `mc/ui/game.rs` feeds it the mouse, the wheel, the keys and the typed text, and takes its saved settings back into the mod's live state.

## Standalone tests

[`tests.rs`](tests.rs) imports the portable core directly, without building the game or loading Minecraft resources. Compile it with `rustc --edition 2024 --test`, using `-L dependency=<deps>` and `--extern` for Cargo-built `indexmap` (with `serde`), `serde` (with `derive`), `serde_json`, `log`, `tempfile`, `zip` (with `deflate`), and `png` (for the embedded particle sheets). Use the versions in the workspace `Cargo.lock`.
