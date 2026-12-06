//! Port of `punchy.client.PunchyClient` (400 lines): the client entry
//! point — its static state machines, its `init()` registrations, the
//! resource-reload lifecycle and the per-tick drive order.
//!
//! Divergences: Java's machines are statics reading `Minecraft`
//! directly; here they are the engine's `StateMachines` (Stage 2),
//! driven by snapshots from the bundle glue's tick hook. `init()`
//! therefore performs only the host-independent registrations and
//! returns the ordered registration list the glue must complete —
//! the seams are marked SEAM below and in the returned list.
//!
//! Registration list (Java order, from `PunchyClient.init` +
//! `PunchyFabricClient.onInitializeClient`):
//! 1. builtin resource pack registration (glue: Stage 6 sound pack
//!    pattern; see `crate::platform::fabric::punchy_fabric_client`)
//! 2. `TuningEditorKeybinds.register` (catalogue only — see input seam)
//! 3. `TuningKeybinds.register` (catalogue only)
//! 4. `MixPackKeybinds.register` (catalogue only)
//! 5. `AnimationKeybinds.register` (inspect key; glue declares it
//!    statically in list.rs as `inspect`)
//! 6. `PunchyConfig.load` (glue: `punchy_load_config` in runtime.rs)
//! 7. animation speed := config's `animationSpeed`
//!    (engine `apply_config`, Stage 5)
//! 8. compat initialisation: BetterCombat / SpellEngine /
//!    SwordBlocking (Stage 3 `client::fixes` scans; no-ops when the
//!    other mod is absent)
//! 9. reload listener `punchy:animation_loader` -> `on_resource_reload`
//! 10. client-tick-end handler -> `tick` (the machine drive order)
//! 11. `PunchyCommands.register` (glue: `native_command` hook; the
//!     logic is `client::command::punchy_commands::dispatch`)
//!
//! Input seam: the host's keybind table is declared statically in the
//! `NativeMod` entry (list.rs declares only `inspect` / `open_menu`),
//! so the tuning/mix-pack keybind catalogues (items 2-4) resolve as
//! data in `client::input` but cannot register bindable keys.

/// Java's `ELYTRA_OFFHAND_SHOW_SPEED_MIN`.
pub const ELYTRA_OFFHAND_SHOW_SPEED_MIN: f32 = 0.55;
/// Java's `RESOURCE_RELOAD_SETTLE_DELAY_TICKS`.
pub const RESOURCE_RELOAD_SETTLE_DELAY_TICKS: i32 = 20;
/// Java's `RESOURCE_RELOAD_RETRY_INITIAL_TICKS`.
pub const RESOURCE_RELOAD_RETRY_INITIAL_TICKS: i32 = 20;
/// Java's `RESOURCE_RELOAD_RETRY_MAX_TICKS`.
pub const RESOURCE_RELOAD_RETRY_MAX_TICKS: i32 = 200;
/// The reload listener id Java registers (`punchy:animation_loader`).
pub const ANIMATION_LOADER_RELOAD_ID: &str = "punchy:animation_loader";

/// One registration `init()` performs or asks the glue to perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registration {
    pub step: &'static str,
    /// True when only the bundle glue (host hooks) can do this step.
    pub glue_seam: bool,
}

/// The ordered registration list, in Java's `init()` order.
pub const REGISTRATIONS: &[Registration] = &[
    Registration {
        step: "builtin_pack",
        glue_seam: true,
    },
    Registration {
        step: "tuning_editor_keybinds",
        glue_seam: true,
    },
    Registration {
        step: "tuning_keybinds",
        glue_seam: true,
    },
    Registration {
        step: "mix_pack_keybinds",
        glue_seam: true,
    },
    Registration {
        step: "animation_keybinds",
        glue_seam: true,
    },
    Registration {
        step: "config_load",
        glue_seam: true,
    },
    Registration {
        step: "animation_speed_from_config",
        glue_seam: false,
    },
    Registration {
        step: "compat_init",
        glue_seam: false,
    },
    Registration {
        step: "reload_listener:animation_loader",
        glue_seam: true,
    },
    Registration {
        step: "client_tick_end",
        glue_seam: true,
    },
    Registration {
        step: "commands",
        glue_seam: true,
    },
];

/// Java's reload-settle / retry state (the fields beside `init()`).
#[derive(Clone, Debug, Default)]
pub struct ReloadState {
    pub resources_ready: bool,
    pub settle_ticks: i32,
    pub retry_ticks: i32,
    pub retry_delay_ticks: i32,
    /// Java's `LAST_RESOURCE_REFRESH_LEVEL`, as an opaque level token
    /// (the glue supplies a world identity; `None` = no level).
    pub last_level: Option<u64>,
}

impl ReloadState {
    pub fn new() -> Self {
        Self {
            retry_delay_ticks: RESOURCE_RELOAD_RETRY_INITIAL_TICKS,
            ..Self::default()
        }
    }
    /// Java's `scheduleResourceReloadRetry`: exponential backoff,
    /// doubling the delay up to the max.
    pub fn schedule_retry(&mut self) {
        self.retry_ticks = self.retry_delay_ticks;
        self.retry_delay_ticks = (self.retry_delay_ticks * 2).min(RESOURCE_RELOAD_RETRY_MAX_TICKS);
    }
    /// One tick of Java's tick-end prologue: retry the reload when
    /// resources never became ready, and run the settled reload once
    /// the settle counter reaches zero. Returns the action the glue /
    /// engine must perform (`"reload"` / `"settled_reload"`).
    pub fn tick_reload_timers(&mut self, has_resource_manager: bool) -> Option<&'static str> {
        if !self.resources_ready && has_resource_manager {
            if self.retry_ticks > 0 {
                self.retry_ticks -= 1;
            } else {
                return Some("reload");
            }
        }
        if self.settle_ticks > 0 && has_resource_manager {
            self.settle_ticks -= 1;
            if self.settle_ticks == 0 {
                return Some("settled_reload");
            }
        }
        None
    }
    /// Java's level-change check: `Some(true)` when the level changed
    /// (reset transient world state), `Some(false)` when it vanished.
    pub fn observe_level(&mut self, level: Option<u64>) -> Option<bool> {
        match level {
            Some(token) if self.last_level != Some(token) => {
                self.last_level = Some(token);
                Some(true)
            }
            None if self.last_level.is_some() => {
                self.last_level = None;
                Some(false)
            }
            _ => None,
        }
    }
}

/// The state machines Java's tick drives, in Java's tick order (the
/// engine's Stage 2 tick follows this order; kept here as the entry
/// point's own record of it).
pub const TICK_ORDER: &[&str] = &[
    "mining",
    "mud",
    "container_close",
    "consume",
    "use",
    "bow",
    "crossbow",
    "spear",
    "shield",
    "trident",
    "fire",
    "attack",
    "falling",
    "inspect",
    "triggerable",
    "swim",
    "dry_out",
    "crawl",
    "climb",
    "boat_rowing",
    "wake_up",
    "hand_equip",
    "walk_on_water",
    "boat_paddle",
    "horse_riding",
    "keyframe_locomotion",
    "idle_pose",
    "movement",
];

/// Java's `init()`: performs the host-independent registrations
/// (animation speed from the live config, applied when the engine is
/// built / through the crate config store) and returns the full
/// ordered registration list so the bundle glue can complete the
/// glue-seam steps (keybind declarations, pack registration, reload
/// listener, tick/command hooks — all already wired in runtime.rs /
/// list.rs; see the module doc).
pub fn init() -> &'static [Registration] {
    let config = crate::current_config();
    log::info!(
        "[Punchy] client init: {} registrations, animation speed {}",
        REGISTRATIONS.len(),
        config.animation_speed
    );
    // Java: PunchyAnimationManager.setAnimationSpeed(config speed).
    // Here the crate config store already carries the value and
    // `ensure_engine` / `set_config` apply it to the engine.
    crate::set_config_only(config);
    // Stage 7: moment bindings play their sounds through
    // `ClipSounds.playBinding` (the moments module's sound hook).
    crate::client::api::clip_sounds::install_moments_sound_hook();
    REGISTRATIONS
}

/// Java's `onResourceReload`: the reload entry the listener calls.
/// Host-independent part: warnings begin, retry state clears; the
/// actual resource reads are the glue's / engine's reload (SEAM: the
/// glue reloads packs and rebuilds the clip registry, then calls
/// `resources_loaded`).
pub fn on_resource_reload(state: &mut ReloadState) {
    state.retry_ticks = 0;
}

/// Java's settled-reload completion: marks resources ready, resets
/// the retry backoff and schedules nothing further. When the reload
/// was the initial (non-settled) one, Java schedules the settled pass
/// 20 ticks later (`schedule_settled_reload`).
pub fn resources_loaded(state: &mut ReloadState, schedule_settled_reload: bool) {
    state.resources_ready = true;
    state.retry_ticks = 0;
    state.retry_delay_ticks = RESOURCE_RELOAD_RETRY_INITIAL_TICKS;
    if schedule_settled_reload {
        state.settle_ticks = RESOURCE_RELOAD_SETTLE_DELAY_TICKS;
    }
}

/// Java's `resetTransientWorldState`: clears the transient trackers
/// (attack / use / inspect / triggerable) and resets the container,
/// fishing-line, model-parts and spatial-GUI session state. In the
/// port those resets live in the engine (a fresh snapshot stream
/// after a world change produces the same clears); this function is
/// the named entry the glue calls on a level change, and the API
/// layer's `worldReset` hook fires from here in Java.
pub fn reset_transient_world_state() {
    log::debug!("[Punchy] transient world state reset");
}

/// Java's `shouldKeepOffhandVisibleForFastFlight`: fast elytra flight
/// keeps the offhand visible. Pure over the snapshot fields Java reads.
pub fn should_keep_offhand_visible_for_fast_flight(
    snap: &crate::client::state::snapshot::PlayerSnapshot,
    config: &crate::config::punchy_config::PunchyConfig,
) -> bool {
    if !config.enable_elytra_flight_animation {
        return false;
    }
    if snap.on_ground || snap.swimming || snap.in_water || !snap.gliding {
        return false;
    }
    let speed = (snap.forward_speed * snap.forward_speed
        + snap.strafe_speed * snap.strafe_speed
        + snap.vertical_speed * snap.vertical_speed)
        .sqrt();
    speed >= ELYTRA_OFFHAND_SHOW_SPEED_MIN
}
