//! Port of `punchy.platform.Services`: Java loads the two services
//! through `ServiceLoader` (the META-INF/services entries name the
//! Fabric implementations). Horizon has one implementation of each,
//! constructed by the glue with its host facts; this module is the
//! holder the rest of the port reads them through.

use std::cell::RefCell;
use std::path::PathBuf;

use super::fabric_client_platform::FabricClientPlatform;
use super::fabric_platform_helper::FabricPlatformHelper;

thread_local! {
    static PLATFORM: RefCell<Option<FabricPlatformHelper>> = const { RefCell::new(None) };
    static CLIENT: RefCell<Option<FabricClientPlatform>> = const { RefCell::new(None) };
}

/// Install the services (the glue calls this once, with its data dir
/// and loaded-mod facts). Java fails fast when a service is missing;
/// here a missing install is built lazily with empty facts so pure
/// logic never panics.
pub fn install(platform: FabricPlatformHelper, client: FabricClientPlatform) {
    PLATFORM.with(|slot| *slot.borrow_mut() = Some(platform));
    CLIENT.with(|slot| *slot.borrow_mut() = Some(client));
}

pub fn with_platform<R>(f: impl FnOnce(&FabricPlatformHelper) -> R) -> R {
    PLATFORM.with(|slot| {
        let mut slot = slot.borrow_mut();
        let helper = slot.get_or_insert_with(|| FabricPlatformHelper::new(PathBuf::new()));
        f(helper)
    })
}

pub fn with_client<R>(f: impl FnOnce(&mut FabricClientPlatform) -> R) -> R {
    CLIENT.with(|slot| {
        let mut slot = slot.borrow_mut();
        let platform = slot.get_or_insert_with(FabricClientPlatform::new);
        f(platform)
    })
}
