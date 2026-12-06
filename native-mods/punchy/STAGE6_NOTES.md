# Punchy port — Stage 6 notes (sound playback)

Stage 6 turns the sound *triggering* of Stages 2–5 (the animation
sound cursor, the scan, `InspectSound`) into actual playback: when
the scan crosses a sound keyframe, the mapped event now plays
through the host, with Java's volume/pitch/placement rules, and the
mod's sounds are registered with the client's sound system.

**Audible in-game verification is still owed.** Nothing in this
stage could be heard from the build machine: the wiring is proven
by the decision-level tests (the exact events, volumes and order
the host is asked to play) and by the shipped-data verification,
not by listening. A device pass should confirm the sounds are
audible, at sane volumes, and stop when a clip is interrupted.

## The playback path, and why

Sounds play through the host's native-mod local-sound surface:

- `Game::play_local_sound(&SoundPlay, after)` (`mod_api::SoundPlay`)
  — the same call the client's own screens use for
  `minecraft:ui.button.click`. `SoundPlay::ui(id)` is the host's
  `SimpleSoundInstance.forUI` equivalent (listener-relative, no
  attenuation); `SoundPlay::at(id, source, pos)` is the positioned
  instance. Both take `.with_volume(..)` / `.with_pitch(..)`, and
  the call returns a `SoundRef` handle.
- `Game::sound_stop(SoundRef)` stops a started play; the manager's
  stop/forget signals (below) drive it. (These two, and
  `sound_events()`, are `pub(super)` on the game module; the game's
  build flattens `game/**` into direct children of `crate::game`,
  so the glue — itself a child of `crate::game` — can call them,
  the same reach sibling glue uses for `packs::packs_dir()`.)
- The simpler string API (`native_play_local_sound`) was not used:
  it is always positioned and returns no handle, so Java's
  stop-on-new-playback behaviour would be impossible.

Per tick the cost is one mutex lock and three `Vec` drains in the
engine; the client's event list is read once and cached (the host
warns it builds a fresh list per call), and resolution only runs
on ticks that actually produced sounds.

## Registration: the bundled sound pack

The client only plays events its loaded resources define, so the
mod's sounds are registered the way sibling mods register theirs:
a bundled resource pack. `mixins/punchy/data/punchy-pack.zip`
(24 entries: `pack.mcmeta`, `assets/punchy/sounds.json`, the 22
`.ogg`s under `assets/punchy/sounds/animationssounds/`) is written
to the packs folder, enabled in the settings and reloaded on the
first tick (`punchy_ensure_sound_pack`, the Hold My Items pattern),
which makes every `punchy:animationssounds/*` event real. The zip
is generated deterministically from the mod's `assets/` tree
(fixed zip timestamps); regenerate it if the sounds change.

## What was ported

- `src/client/api/clip_sounds.rs` — `ClipSounds.decide`: the
  stored entry (`name|v=…|p=…|r=…|c=…|a=…`) becomes a `Play`
  (event-ness from a `:` in the name, volume ≥ 0, pitch clamped to
  [0.05, 4], the pitch-range spread applied from a caller-supplied
  roll in [-1, 1]). `with_options` (the encoder) is ported too;
  the loaders do not apply it yet, as in Stage 1. The API **sound
  routes** are not ported — they are Stage 7's surface, and with
  none registered Java's route loop is a no-op, which this
  reproduces exactly.
- `src/client/api/mc_clip_sounds.rs` — `McClipSounds.play` as a
  decision (`resolve`): see the rules below. Existence checks are
  caller-supplied closures, so tests resolve against the shipped
  data and the glue against the client's resources.
- The manager's scan (`PunchyAnimationManager::update_sound_effects`)
  now *decides* at scan time instead of queueing raw names:
  `take_pending_sounds() -> Vec<String>` is replaced (clean break,
  no alias) by `take_pending_plays() -> Vec<PendingPlay>`, where a
  `PendingPlay` is the decided `Play` plus the scale of its moment.
  The pitch-range roll comes from a small xorshift in the manager
  (Java draws from `ThreadLocalRandom`).
- `InspectSound.flushed` moved in `PunchyEngine::tick` to right
  after the coordinator flush — Java calls it from the
  coordinator, *before* the sound scan, so an inspect playback's
  own first sounds already scale by the inspect volume. (Stage 2
  had it after the scan; the order is now Java's.)
- The engine exposes `take_sound_plays()` (tracked plays,
  untracked plays, and the stop/forget pair); `lib.rs` mirrors it
  as `engine_take_sound_plays()` for the glue.

## Volume / pitch / placement rules (Java's, per sound class)

- **File sounds** (plain names — all shipped clip sounds): event
  `punchy:animationssounds/<name>`, base volume **0.25**.
- **Event sounds** (name contains `:`): that event, base volume
  **1.0**, skipped with a warn-once when the event is not defined.
- A file sound is skipped when neither its `.ogg` ships nor its
  event is defined. In the glue the `.ogg` check is read through
  the event-defined check: the bundled pack registers one event
  per shipped `.ogg` (the verification below ties the two sets
  together), so they are the same fact for this mod's sounds.
- Final volume = base × the entry's `v=` option (default 1) × the
  caller's scale. Pitch = the entry's `p=` (default 1) ± the `r=`
  spread, clamped to [0.05, 4]. Entry-level volume/pitch inside
  sounds.json itself (e.g. the cake `cheer` entry's 0.6) is applied
  by the client's sound engine, as in vanilla — not by this code.
- **Inspect sounds**: while the current playback is the inspect
  playback (`InspectSound.playing(playbackId)`), the scale is the
  config's `inspectVolume` (Stage 5's real config, applied to the
  manager in `apply_config`); at ≤ 0.001 the sound is not played
  at all. All other playbacks use scale 1.
- **Placement**: listener-relative (`SoundPlay::ui`) unless the
  entry is positional (`a=true`) or names a category (`c=`) — then
  positioned at the player's eye position on that category's
  source (Java's name/plural/enum-name lookup, Master when it
  matches nothing). All shipped entries are plain names, so in
  practice everything plays listener-relative, as in Java.

## Stopping (Java's active-sound list)

The glue keeps the `SoundRef` of every tracked play it starts:

- a **new playback** starts → the previous playback's sounds stop
  (Java's `stopActiveAnimationSounds` on `newPlayback`);
- a clip **cut short** (stopped, disabled sounds, no clip) → stop;
- a clip that **finished naturally** → the handles are only
  forgotten, so its last sounds ring out (Java clears the list
  without stopping).

`playModelPartAnimationSound`'s plays are untracked in Java (a
null active list); the manager queues them separately
(`take_untracked_plays`) and the glue never stores their handles.

## Event mapping (verified against the shipped data)

Merged `assets/punchy/sounds.json`: **22 keys**, all
`animationssounds/*`; **22 `.ogg` files** ship. Resolution:

- 17 keys → their same-named `.ogg`;
- `animationssounds/move32` → `move3.ogg` (a sounds.json alias;
  `move32.ogg` ships but is unreferenced, as in Java);
- 4 keys are `{"type": "event"}` references to vanilla events and
  have no `.ogg` of their own in the mapping (same-named `.ogg`s
  ship unused, as in Java): `punchy_cake_candle` →
  `minecraft:block.candle.place`, `punchy_cake_ignite` →
  `minecraft:item.flintandsteel.use`, `punchy_cake_blow` →
  `minecraft:block.candle.extinguish`, `punchy_cake_cheer` →
  `minecraft:entity.player.levelup` (entry volume 0.6);
- 0 keys fail to resolve. `pancada_chaves.ogg` ships unreferenced
  by any key or FP clip (a third-person/pack sound in Java).

So a clip sound name `X` plays the event
`punchy:animationssounds/X`, and the client's sound engine follows
the mapping above — including the cake clips, whose candle/ignite/
blow/cheer sounds are the vanilla events.

## Deferred / not wired, and why

- **`ArmClipPulses` is not sound triggering.** Java ticks it from
  `updateSoundEffects`, but it is a timecode-crossing tracker for
  the glow/Moments emitters (`pulse(emitter, name, timecode)`);
  no sound decision reads it. Stage 3's `arm_clip_pulses.rs` (the
  channel-map form) stands; the Java-shaped tracker belongs with
  the glow/Moments work (Stage 7), not here.
- **The bedrock item manager's own sound scan**
  (`BedrockItemAnimationManager.updateSoundEffects`, playing via
  `playModelPartAnimationSound`) is not ported: every shipped
  punchycake item animation file contains **zero** `sound_effects`
  (verified by script over `assets/punchycake/animations/`), so
  there is nothing for it to play — all shipped cake/gift sounds
  live in the FP clips the main scan already covers. The
  entry point (`play_model_part_sound`, untracked queue) is in
  place for when a pack brings item-embedded sounds.
- **Sound routes and moment bindings** (`ClipSounds`' Stage 7
  API) — see above.
- **Audible in-game verification** — owed, see the top of this
  file. Also owed with it: confirming the bundled pack enables
  itself on a fresh install (the settings write + reload path is
  the sibling-proven one, but it has not run on a device here).

## Verification

- `cargo test` in the mod: **39 passed** (the previous 32 plus 7
  new in `tests/stage6_sounds.rs`): the spot-check clips
  (`new_inspect_right`, `new_inspect_pickaxe_right`,
  `use_bow_right`, `use_bow_shoot_right`, `hand_in_sword_pose_test`,
  `hand_in_punchy_cake`, `punchy_gift_inspect_right`) emit exactly
  the expected event sequences in order — repeats at distinct
  keyframes included, no duplicates, none missing — at volume
  0.25 / pitch 1, resolved against the shipped sounds.json and
  `.ogg` set; the inspect volume scales the inspect playback
  (0.5 → 0.125) and mutes it at 0, without touching other
  playbacks; `decide` option parsing/clamping and `resolve`'s
  base volumes and gates are unit-tested; a new playback requests
  a stop and a natural finish requests a forget.
- sounds.json → `.ogg` script: 22 keys, 0 unresolved (17 direct,
  1 alias, 4 vanilla-event references), 22 `.ogg` files on disk.
- `cargo fmt --check`: clean.
- `cargo check -p horizon-client` (CARGO_BUILD_JOBS=1): zero
  diagnostics mentioning punchy; the only error is the known
  pre-existing desktop `options.rs` `draw_wardrobe_preview` one.
