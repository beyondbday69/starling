# 3D GUI

A native mod for Horizon/Starling that renders the **inventory screen only**
as a floating 3D panel in front of the camera — tilted, with a gentle
mouse/touch parallax — while every slot stays exactly clickable.

Design rules:

- Inventory only. No other screen is ever transformed (creative inventory
  counts: it is the same screen with tabs).
- The panel is **anchored in the world**: placed once, in front of the
  player, at the moment the inventory opens. It does not follow the
  camera; looking around only changes how it is projected and tapped.
- Drawing and clicking share one math core (`src/panel.rs`): the four
  projected corners for rendering, and the exact inverse ray-plane mapping
  for taps, so the point you see is the point you click. Both directions
  are roundtrip-tested, including panel edges.

Layout mirrors the other native mods: the engine tree lives in
`mixins/gui3d/src/` (many small files, unit-tested with `cargo test`), the
game glue in `mixins/gui3d/runtime.rs`, and the bundle manifest in
`mixins/gui3d/horizon-mixin.toml`. The CI build consumes a generated
single-file module; regenerate it with `tools/amalgamate.py` after any
`src/` change.

Stages:

1. Engine core: config, 3D math, panel projection + inverse input mapping. ✅
2. Glue: inventory open/close detection, panel rendering, input remapping. ✅
3. Mod-menu settings (tilt, distance, parallax).
4. APK build.
