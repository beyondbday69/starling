//! Stage 6 tests: the sound scan's decided plays, resolved the way
//! the glue resolves them (Java's `McClipSounds.play`) against the
//! shipped data — the SoundNames spot-check clips must emit exactly
//! the expected events in order, file sounds at the 0.25 base
//! volume, and the inspect volume must scale (and be able to mute)
//! the inspect playback's sounds.

use std::collections::HashSet;

use horizon_mod_punchy::client::animation::punchy_animation_manager::{
    ClipRegistry, PunchyAnimationManager,
};
use horizon_mod_punchy::client::api::clip_sounds;
use horizon_mod_punchy::client::api::mc_clip_sounds::{self, ResolvedSound};
use horizon_mod_punchy::parse_builtin;

const DT: f32 = 1.0 / 240.0;

fn make_manager() -> PunchyAnimationManager {
    let read = |path: &str| {
        let full = format!("{}/assets/punchy/{path}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("read {full}: {e}"))
    };
    let builtin = parse_builtin(
        &read("animations/player.animation.json"),
        &read("animations/player_3_p.animation.json"),
    );
    let mut manager = PunchyAnimationManager::new(ClipRegistry::from_clips(builtin.first_person));
    manager.set_animation_speed(1.0);
    manager
}

/// The event ids the shipped sounds.json defines (the bundled
/// pack's registrations), for the resolution checks.
fn shipped_event_ids() -> HashSet<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/punchy/sounds.json");
    let text = std::fs::read_to_string(path).expect("sounds.json");
    let json: serde_json::Value = serde_json::from_str(&text).expect("sounds.json parses");
    json.as_object()
        .expect("sounds.json object")
        .keys()
        .map(|key| format!("punchy:{key}"))
        .collect()
}

/// Resolve one decided play against the shipped data: an event is
/// defined when it is a vanilla id (no `punchy:` namespace — the
/// test cannot enumerate vanilla's table, and the spot-check clips
/// only use file sounds) or a shipped sounds.json key; a file
/// sound is available when its .ogg ships.
fn resolve_shipped(
    play: &clip_sounds::Play,
    scale: f32,
    events: &HashSet<String>,
) -> Option<ResolvedSound> {
    mc_clip_sounds::resolve(
        play,
        scale,
        |id| !id.starts_with("punchy:") || events.contains(id),
        |name| {
            let path = format!(
                "{}/assets/punchy/sounds/animationssounds/{name}.ogg",
                env!("CARGO_MANIFEST_DIR")
            );
            std::path::Path::new(&path).exists()
        },
    )
}

/// Play a clip on the manager's handler and step the scan,
/// collecting every resolved sound in order.
fn drive(
    manager: &mut PunchyAnimationManager,
    clip_name: &str,
    seconds: f32,
    events: &HashSet<String>,
) -> Vec<ResolvedSound> {
    let clip = manager
        .registry
        .get(clip_name)
        .unwrap_or_else(|| panic!("clip {clip_name}"));
    manager.pose_handler.play(clip);
    drive_playing(manager, seconds, events)
}

fn drive_playing(
    manager: &mut PunchyAnimationManager,
    seconds: f32,
    events: &HashSet<String>,
) -> Vec<ResolvedSound> {
    let mut out = Vec::new();
    let steps = (seconds / DT).ceil() as i32;
    for _ in 0..steps {
        manager.pose_handler.tick(DT, 1.0);
        manager.update_sound_effects();
        for pending in manager.take_pending_plays() {
            let resolved = resolve_shipped(&pending.play, pending.scale, events)
                .expect("every spot-check sound resolves against the shipped data");
            out.push(resolved);
        }
    }
    out
}

fn ids(sounds: &[ResolvedSound]) -> Vec<String> {
    sounds.iter().map(|s| s.event_id.clone()).collect()
}

fn prefixed(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| format!("punchy:animationssounds/{name}"))
        .collect()
}

#[test]
fn inspect_sword_sounds_match_spot_check() {
    let events = shipped_event_ids();
    let mut manager = make_manager();
    let sounds = drive(&mut manager, "new_inspect_right", 9.0, &events);
    assert_eq!(
        ids(&sounds),
        prefixed(&[
            "firstspinv2",
            "spin2",
            "move3",
            "sword-attack2",
            "lastspinv2"
        ])
    );
    for sound in &sounds {
        assert_eq!(sound.volume, 0.25, "file sounds play at the 0.25 base");
        assert_eq!(sound.pitch, 1.0);
        assert!(!sound.positional, "plain clip sounds are listener sounds");
    }
}

#[test]
fn inspect_pickaxe_sounds_match_spot_check() {
    let events = shipped_event_ids();
    let mut manager = make_manager();
    let sounds = drive(&mut manager, "new_inspect_pickaxe_right", 12.6, &events);
    assert_eq!(
        ids(&sounds),
        prefixed(&[
            "move1",
            "move2",
            "move4",
            "move32",
            "hitrockv2",
            "move32",
            "hitrockv2",
            "move32",
            "hitrockv2",
            "diamond",
            "move1",
            "move4",
            "move4",
        ]),
        "repeats at distinct keyframes are distinct plays, not duplicates"
    );
}

#[test]
fn bow_cake_and_gift_sounds_match_spot_check() {
    let events = shipped_event_ids();
    let mut manager = make_manager();
    let sounds = drive(&mut manager, "use_bow_right", 1.5, &events);
    assert_eq!(ids(&sounds), prefixed(&["load_bow"]));
    let sounds = drive(&mut manager, "use_bow_shoot_right", 0.6, &events);
    assert_eq!(ids(&sounds), prefixed(&["load_bow"]));
    let sounds = drive(&mut manager, "hand_in_sword_pose_test", 0.6, &events);
    assert_eq!(ids(&sounds), prefixed(&["firstspinv2"]));

    let mut manager = make_manager();
    let sounds = drive(&mut manager, "hand_in_punchy_cake", 7.2, &events);
    assert_eq!(
        ids(&sounds),
        prefixed(&[
            "punchy_cake_candle",
            "punchy_cake_candle",
            "punchy_cake_ignite",
            "punchy_cake_ignite",
            "punchy_cake_candle",
            "punchy_cake_ignite",
        ])
    );
    let sounds = drive(&mut manager, "punchy_gift_inspect_right", 9.6, &events);
    assert_eq!(
        ids(&sounds),
        prefixed(&[
            "punchy_gift_lid",
            "punchy_gift_note",
            "punchy_gift_drop",
            "punchy_gift_reveal",
            "punchy_gift_hop",
        ])
    );
}

#[test]
fn inspect_volume_scales_and_mutes_inspect_sounds() {
    let events = shipped_event_ids();
    // The inspect playback at half volume: every sound at 0.25 * 0.5.
    let mut manager = make_manager();
    manager.inspect_volume = 0.5;
    let clip = manager.registry.get("new_inspect_right").expect("clip");
    manager.pose_handler.play(clip);
    manager.inspect_sound.requested(100.0);
    manager
        .inspect_sound
        .flushed(100.0, manager.pose_handler.playback_id());
    let sounds = drive_playing(&mut manager, 9.0, &events);
    assert_eq!(sounds.len(), 5);
    for sound in &sounds {
        assert_eq!(sound.volume, 0.125);
    }
    // A non-inspect playback is not scaled by the inspect volume.
    let sounds = drive(&mut manager, "use_bow_right", 1.5, &events);
    assert_eq!(sounds.len(), 1);
    assert_eq!(sounds[0].volume, 0.25);
    // Volume 0 mutes the inspect playback outright (Java's <= 0.001).
    let mut manager = make_manager();
    manager.inspect_volume = 0.0;
    let clip = manager.registry.get("new_inspect_right").expect("clip");
    manager.pose_handler.play(clip);
    manager.inspect_sound.requested(100.0);
    manager
        .inspect_sound
        .flushed(100.0, manager.pose_handler.playback_id());
    let sounds = drive_playing(&mut manager, 9.0, &events);
    assert!(
        sounds.is_empty(),
        "inspect volume 0 plays no inspect sounds"
    );
}

#[test]
fn decide_parses_stored_options() {
    let plain = clip_sounds::decide("move1", false, 0.0).expect("plain name");
    assert_eq!(plain.sound, "move1");
    assert!(!plain.event);
    assert_eq!(plain.volume, 1.0);
    assert_eq!(plain.pitch, 1.0);
    assert!(!plain.positional);
    assert_eq!(plain.category, None);

    let opted = clip_sounds::decide("move1|v=0.5|p=1.2", false, 0.0).expect("options");
    assert_eq!(opted.volume, 0.5);
    assert_eq!(opted.pitch, 1.2);

    let clamped = clip_sounds::decide("move1|p=9", false, 0.0).expect("clamp");
    assert_eq!(clamped.pitch, 4.0);

    let spread = clip_sounds::decide("move1|r=0.2", false, 0.5).expect("range");
    assert!((spread.pitch - 1.1).abs() < 1e-6, "pitch += roll * range");

    let placed = clip_sounds::decide("move1|c=blocks|a=true", false, 0.0).expect("placed");
    assert_eq!(placed.category.as_deref(), Some("blocks"));
    assert!(placed.positional);

    let event = clip_sounds::decide("minecraft:entity.player.levelup", false, 0.0).expect("event");
    assert!(event.event);

    assert!(clip_sounds::decide("", false, 0.0).is_none());
    assert!(clip_sounds::decide("not a sound!", false, 0.0).is_none());
}

#[test]
fn resolve_applies_base_volumes_and_gates() {
    let file = clip_sounds::decide("move1", false, 0.0).expect("file");
    let resolved = mc_clip_sounds::resolve(&file, 1.0, |_| true, |_| true).expect("resolves");
    assert_eq!(resolved.event_id, "punchy:animationssounds/move1");
    assert_eq!(resolved.volume, 0.25);
    assert!(!resolved.positional);

    let event = clip_sounds::decide("minecraft:entity.player.levelup", false, 0.0).expect("event");
    let resolved = mc_clip_sounds::resolve(&event, 0.5, |_| true, |_| false).expect("resolves");
    assert_eq!(resolved.volume, 0.5, "event sounds use the 1.0 base");

    // A file sound with neither the .ogg nor the event is skipped;
    // an undefined event sound is skipped.
    assert!(mc_clip_sounds::resolve(&file, 1.0, |_| false, |_| false).is_none());
    assert!(mc_clip_sounds::resolve(&event, 1.0, |_| false, |_| true).is_none());

    let placed = clip_sounds::decide("move1|c=blocks", false, 0.0).expect("placed");
    let resolved = mc_clip_sounds::resolve(&placed, 1.0, |_| true, |_| true).expect("resolves");
    assert!(resolved.positional, "a category makes the play positioned");
    assert_eq!(resolved.category.as_deref(), Some("blocks"));
}

#[test]
fn new_playback_stops_and_natural_finish_forgets() {
    let mut manager = make_manager();
    let clip = manager.registry.get("use_bow_shoot_right").expect("clip");
    manager.pose_handler.play(clip);
    manager.pose_handler.tick(DT, 1.0);
    manager.update_sound_effects();
    let _ = manager.take_pending_plays();
    let _ = manager.take_sound_control();
    // Run the short clip out; the scan after its natural finish
    // forgets the active list instead of stopping it.
    let mut control = (false, false);
    for _ in 0..(3.0 / DT) as i32 {
        manager.pose_handler.tick(DT, 1.0);
        manager.update_sound_effects();
        let _ = manager.take_pending_plays();
        let drained = manager.take_sound_control();
        if drained != (false, false) {
            control = drained;
        }
    }
    assert_eq!(control, (false, true), "natural finish forgets, not stops");
    // Starting another playback asks for the previous sounds to stop.
    let clip = manager.registry.get("use_bow_right").expect("clip");
    manager.pose_handler.play(clip);
    manager.pose_handler.tick(DT, 1.0);
    manager.update_sound_effects();
    let (stop, _) = manager.take_sound_control();
    assert!(stop, "a new playback stops the active sounds");
}
