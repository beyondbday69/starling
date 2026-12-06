# Punchy port — Stage 1 notes (assets + animation data/io)

Stage 1 of the Punchy 3.2b → Horizon port (see `~/workspace/punchy-port/STAGES.md`):
the standalone native mod `native-mods/punchy/` exists, carries every direct-copy
asset, and its animation data model + loaders are ported and verified against the
bundled animation files. No hooks beyond `list` registration; nothing renders yet.

## Files created

- `horizon-native.json` — id `punchy`, version `3.2b`, name/authors/description
  carried from the Fabric mod's `fabric.mod.json`.
- `Cargo.toml` — standalone crate `horizon-mod-punchy` (the zoom/fallingtrees
  pattern: the same module tree the bundle injects is the cargo lib, so its
  tests run without a Horizon build). Deps: `serde_json`, `log` — both already
  dependencies of `horizon-client`.
- `mixins/punchy/horizon-mixin.toml` — one `[[module]]` (the `src/` tree,
  injected as `crate::game::punchy`) and ONLY the `list` injection
  (`native_mods`), per Stage 1.
- `mixins/punchy/list.rs` — registration glue: pushes the `NativeMod` row and,
  once per process, loads the two bundled animation files through the ported
  loaders and logs their clip/bone/keyframe counts (`log::info!`, the host log
  path other injected mods use). The file texts come from
  `crate::native_data!("punchy", …)`, i.e. the bundle's `data/` folder staged
  as `native-data/punchy/` (the Hold My Items pattern).
- `mixins/punchy/data/{player.animation.json, player_3_p.animation.json}` —
  the two animation files again, in the bundle `data/` staging layout the
  `native_data!` macro reads. (`assets/` below is the canonical asset tree;
  this is the build-staged copy.)
- `mixins/punchy/src/…` — the ported modules, below.
- `tests/load_builtin.rs` — the Stage 1 verification test.
- `assets/…` — the asset tree, below.

## Java → Rust correspondence (Stage 1 rows of PORT_MAP.md)

| Java | Rust |
|---|---|
| `client/animation/data/AnimationClip.java` | `src/client/animation/data/animation_clip.rs` |
| `client/animation/data/AnimationExpression.java` | `src/client/animation/data/animation_expression.rs` |
| `client/animation/data/BoneTrack.java` | `src/client/animation/data/bone_track.rs` |
| `client/animation/data/Keyframe.java` | `src/client/animation/data/keyframe.rs` |
| `client/animation/data/VectorExpression.java` | `src/client/animation/data/vector_expression.rs` |
| `client/animation/io/PunchyAnimationLoader.java` | `src/client/animation/io/punchy_animation_loader.rs` |
| `client/animation/io/PunchyThirdPersonAnimationLoader.java` | `src/client/animation/io/punchy_third_person_animation_loader.rs` |
| `client/animation/Easing.java` | `src/client/animation/easing.rs` |
| `client/animation/KeyEasing.java` | `src/client/animation/key_easing.rs` |
| `client/animation/KeyframeChannels.java` | `src/client/animation/keyframe_channels.rs` |

Plus one file with no Java counterpart: `src/client/animation/data/math.rs` —
the pieces of JOML `Vector3f`/`Quaternionf` the data model uses (`Vec3`,
`Quat` with JOML composition orders, and `TimeKey`, the total-order float key
matching Java `TreeMap<Float, _>` key ordering).

Porting decisions, by behaviour:

- **Expressions**: `AnimationExpression::compile` is the Java
  `original$compile` parser for every source. The Java `compile` first tries
  the Stage 7 API's `Expr.compileKeyframe` for new-name expressions; that API
  is Stage 7 and not ported, so new-name expressions evaluate through the
  original parser (unknown identifiers are 0.0, as in Java's fallback path).
  The `p32$program` fast path and `AnimationClip.p32$extras` are likewise
  Stage 7 and not carried. The parser's identifier characters are ASCII
  (Java accepts Unicode letters; the shipped animation files are ASCII).
  One Java parser quirk not reproduced: its function-argument loop hangs on
  a missing comma before `)`; the Rust loop breaks and then fails the parse
  (→ `compile` returns `None`, the same outcome as Java's exception path).
- **Loaders**: the Java loaders read through Minecraft's `ResourceManager`
  and merge resource-pack variants. Horizon has no pack stack for a mod's own
  files, so the entry points take file text/paths: `read_clips` is the Java
  `readClips` (including `aliases`), `load_all_from_str` is `loadAll` over one
  file, and `option_id_from_pack_id` is kept as pure string logic for the
  stages that merge external clips. `ClipSounds.withOptions` (Stage 7 API)
  is not applied to `sound_effects`; the raw entries are read, as the Java
  `original$collectSoundEffects` does. Error granularity matches the Java FP
  loader (a bad clip is skipped, the file loads); the TP loader's Java code
  instead aborts the whole file on a bad clip — the Rust TP loader skips the
  bad clip, which only differs on malformed files.
- **KeyframeChannels**: Java caches the channel split by the identity of a
  track's `TreeMap`. The Rust port builds the split on demand (same values);
  `forget()` exists for call-site parity and does nothing.
- **AnimationClip copy/merge**: Java deep-copies keyframes and shares
  expressions; the Rust `Clone` does the same (expressions are `Rc`s).

## Assets

84 files under `assets/` (verified byte-identical to the zip's files, except
the merged `sounds.json`):

- `assets/punchy/animations/{player.animation.json, player_3_p.animation.json}`,
  `geo/{player.geo.json, player_3_per.geo.json}`, `compat/{tuning_template.json, punchy_cake.json}`
- `assets/punchycake/{animations,geo,definitions}/…` (2 + 4 + 4 files) and
  `assets/punchycake/textures/item/{punchy_birthday_cake.png, punchy_gift.png}`
- `assets/punchy/sounds/animationssounds/` — all 22 OGGs
- `assets/punchy/sounds.json` — **merged** from the mod's and the resource
  pack's `sounds.json` (22 event keys; the two files' keys are disjoint, so
  no conflict resolution was needed; resource-pack entries would win)
- `assets/punchy/textures/…` — menu logo + mcmetas, glyphs, 15 tab icons,
  hand overlays, `powder_snow_outline.png`, font sprite sheets
- `assets/punchy/font/{menu_body.json, menu_title.json}` — copied as-is;
  **Stage 5 risk** (Java bitmap-font provider format), per ASSETS.md
- `assets/punchy/lang/{en_us.json, pt_br.json}`, `menu-credits.txt`, `icon.png`

Not shipped, per ASSETS.md: `fabric.mod.json`, the three mixin JSONs,
`pack.mcmeta` ×2, `META-INF/…`, `pack.png`, `punchysucksss.jpg`.

## Loader verification

`cargo test` in this folder (offline) — `tests/load_builtin.rs` loads both
bundled files through the ported loaders and asserts counts counted
independently from the JSON with a Python script (one keyframe per bone per
distinct channel timestamp, channels merged, exactly the Java semantics):

| File | Clips | Bone tracks | Keyframes |
|---|---|---|---|
| `player.animation.json` | 229 | 706 | 49,056 |
| `player_3_p.animation.json` | 1 | 1 | 15 |

Rust loader counts match the ground truth on both files; the test also
spot-checks `attack_1` / `say_hi` content and expression/easing behaviour.
Result: 2 passed.

## Deferred / not in Stage 1

- All other hook glue (`settings.rs`, `click.rs`, `key.rs`, `frame.rs`,
  `tick.rs`, `hand.rs`, `camera.rs`) — Stages 2–5.
- The animation engine (managers, posing, state machines) — Stage 2.
- `Expr` / `ClipExtras` / `ClipSounds` / `McClipFiles` (Stage 7 API) hooks
  into the expression compiler and loaders, noted above.
- The two font-provider JSONs — Stage 5 risk, kept as-is.
- The `horizon-native.json` here uses the manifest shape of `spatial_gui`'s
  (schema/id/name/version/authors/description); the bundle-hash fields some
  mods carry are produced by the native build, not written by hand.
