//! Low-level Vulkan interop hooks (Android custom driver entry points, pipeline disk cache,
//! and extension/handle queries for `horizon-hdr`).

use std::path::PathBuf;
use std::sync::Weak;
use std::sync::atomic::{AtomicUsize, Ordering};

use ash::vk;
use parking_lot::Mutex;

static CUSTOM_GET_INSTANCE_PROC_ADDR: AtomicUsize = AtomicUsize::new(0);

/// Marker module matching `wgpu::hal::api::Vulkan` for downstream helpers.
pub mod api {
    pub struct Vulkan;
}

/// DX12 disk cache compatibility stub (unused in pure-Vulkan `horizon-vk`).
pub mod dx12 {
    pub mod disk_cache {
        use std::path::PathBuf;

        pub fn set_file(_path: PathBuf) {}
    }
}

/// Vulkan driver and pipeline disk cache helpers.
pub mod vulkan {
    use super::*;

    /// Registers a custom `vkGetInstanceProcAddr` pointer (used on Android when loading
    /// an adrenotools custom GPU driver). Must be called before `Instance::new`.
    pub fn set_custom_get_instance_proc_addr(addr: usize) {
        CUSTOM_GET_INSTANCE_PROC_ADDR.store(addr, Ordering::Release);
    }

    pub(crate) fn custom_get_instance_proc_addr() -> Option<usize> {
        let addr = CUSTOM_GET_INSTANCE_PROC_ADDR.load(Ordering::Acquire);
        (addr != 0).then_some(addr)
    }

    /// Persistent `VkPipelineCache` storage across launches (especially impactful on Android).
    pub mod disk_cache {
        use super::*;

        #[derive(Default)]
        struct CacheState {
            path: Option<PathBuf>,
            devices: Vec<Weak<crate::backend::DeviceInner>>,
        }

        static CACHE: Mutex<CacheState> = Mutex::new(CacheState {
            path: None,
            devices: Vec::new(),
        });

        pub fn set_file(path: PathBuf) {
            CACHE.lock().path = Some(path);
        }

        pub fn enabled() -> bool {
            CACHE.lock().path.is_some()
        }

        pub(crate) fn seed(props: &vk::PhysicalDeviceProperties) -> Option<Vec<u8>> {
            let path = CACHE.lock().path.clone()?;
            let data = std::fs::read(&path).ok()?;
            // Validate a tiny header: vendor + device + pipelineCacheUUID before handing to driver.
            let header_len = 24usize;
            if data.len() <= header_len {
                return None;
            }
            let vendor = u32::from_le_bytes(data[0..4].try_into().ok()?);
            let device = u32::from_le_bytes(data[4..8].try_into().ok()?);
            let uuid = &data[8..24];
            if vendor != props.vendor_id
                || device != props.device_id
                || uuid != props.pipeline_cache_uuid
            {
                return None;
            }
            Some(data[header_len..].to_vec())
        }

        pub(crate) fn register(device: &std::sync::Arc<crate::backend::DeviceInner>) {
            let mut state = CACHE.lock();
            state.devices.retain(|w| w.strong_count() > 0);
            state.devices.push(std::sync::Arc::downgrade(device));
        }

        /// Writes active devices' pipeline cache blobs to the file configured by [`set_file`].
        pub fn save() {
            let (path, devices) = {
                let mut state = CACHE.lock();
                state.devices.retain(|w| w.strong_count() > 0);
                (
                    state.path.clone(),
                    state
                        .devices
                        .iter()
                        .filter_map(Weak::upgrade)
                        .collect::<Vec<_>>(),
                )
            };
            let Some(path) = path else { return };
            let Some(device) = devices.into_iter().last() else {
                return;
            };
            let cache = device.pipeline_cache;
            if cache == vk::PipelineCache::null() {
                return;
            }
            let Ok(blob) = (unsafe { device.raw.get_pipeline_cache_data(cache) }) else {
                return;
            };
            if blob.is_empty() {
                return;
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut out = Vec::with_capacity(24 + blob.len());
            out.extend_from_slice(&device.props.vendor_id.to_le_bytes());
            out.extend_from_slice(&device.props.device_id.to_le_bytes());
            out.extend_from_slice(&device.props.pipeline_cache_uuid);
            out.extend_from_slice(&blob);
            let _ = std::fs::write(path, out);
        }
    }
}
