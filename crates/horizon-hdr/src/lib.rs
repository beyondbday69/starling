//! HDR metadata for the swapchain: the Vulkan calls the crates that forbid unsafe code can't make.
//! Without it a compositor may clip or tone-map everything above 1.0 (80 nits) of an scRGB swapchain.

#[cfg(target_os = "linux")]
pub mod wayland;

/// The opt-in for experimental Vulkan features (hardware ray queries), which device creation
/// refuses without. The game crates forbid unsafe code, so the acknowledgment lives here.
pub fn enable_experimental_features() -> horizon_vk::ExperimentalFeatures {
    // Safety: the token itself opens nothing; it only permits the request.
    unsafe { horizon_vk::ExperimentalFeatures::enabled() }
}

/// The Vulkan device extensions required for hardware ray queries.
pub const RAY_QUERY_EXTENSIONS: [&str; 4] = [
    "VK_KHR_deferred_host_operations",
    "VK_KHR_acceleration_structure",
    "VK_KHR_buffer_device_address",
    "VK_KHR_ray_query",
];

/// Which of [`RAY_QUERY_EXTENSIONS`] this adapter's driver does not list (`None` without
/// a Vulkan adapter to ask). Empty means the driver lists everything ray queries need.
#[cfg(not(target_os = "macos"))]
pub fn ray_query_missing_extensions(adapter: &horizon_vk::Adapter) -> Option<Vec<&'static str>> {
    let instance = adapter.raw_instance()?;
    // Safety: read-only enumeration on the adapter's own physical device.
    let offered =
        unsafe { instance.enumerate_device_extension_properties(adapter.raw_physical_device()) }
            .ok()?;
    Some(
        RAY_QUERY_EXTENSIONS
            .into_iter()
            .filter(|need| {
                !offered.iter().any(|have| {
                    have.extension_name_as_c_str()
                        .ok()
                        .and_then(|n| n.to_str().ok())
                        == Some(*need)
                })
            })
            .collect(),
    )
}

/// Opens a Vulkan device with `VK_EXT_hdr_metadata` enabled when offered.
/// `horizon-vk` enables `VK_EXT_hdr_metadata` automatically when available, so this delegates
/// directly while keeping the same signature for `surface_setup`.
#[cfg(not(target_os = "macos"))]
pub fn open_vulkan_device(
    adapter: &horizon_vk::Adapter,
    desc: &horizon_vk::DeviceDescriptor<'_>,
) -> Option<Result<(horizon_vk::Device, horizon_vk::Queue), horizon_vk::RequestDeviceError>> {
    if !adapter.has_device_extension(ash::ext::hdr_metadata::NAME) {
        return None;
    }
    Some(adapter.open_with_extra_extensions(desc, &[ash::ext::hdr_metadata::NAME]))
}

/// Experimental features opt-in for hardware ray queries (`gfx/ray_query.rs`).
pub fn experimental_features() -> horizon_vk::ExperimentalFeatures {
    // Safety: acknowledgment required by `DeviceDescriptor::experimental_features`.
    unsafe { horizon_vk::ExperimentalFeatures::enabled() }
}

/// Tells the compositor, through `VK_EXT_hdr_metadata`, that the swapchain's
/// content is BT.709, peaks at `peak` nits and is no darker than `black`.
pub fn set_metadata(
    device: &horizon_vk::Device,
    surface: &horizon_vk::Surface<'_>,
    peak: f32,
    black: f32,
) {
    #[cfg(not(target_os = "macos"))]
    {
        let Some(loader) = device.raw_hdr_metadata() else {
            return;
        };
        if !device.has_enabled_extension(ash::ext::hdr_metadata::NAME) {
            return;
        }
        let Some(swapchain) = surface.raw_swapchain() else {
            return;
        };
        // Safety: a live swapchain of this device, one metadata entry for it.
        unsafe { loader.set_hdr_metadata(&[swapchain], &[metadata(peak, black)]) };
    }
    #[cfg(target_os = "macos")]
    let _ = (device, surface, peak, black);
}

#[cfg(not(target_os = "macos"))]
fn metadata(peak: f32, black: f32) -> ash::vk::HdrMetadataEXT<'static> {
    let xy = |x, y| ash::vk::XYColorEXT { x, y };
    ash::vk::HdrMetadataEXT::default()
        .display_primary_red(xy(0.64, 0.33))
        .display_primary_green(xy(0.30, 0.60))
        .display_primary_blue(xy(0.15, 0.06))
        .white_point(xy(0.3127, 0.3290))
        .max_luminance(peak)
        .min_luminance(black)
        .max_content_light_level(peak)
        // Unknown (CTA-861.3): the game can't know a frame's average ahead of it, and
        // sky or snow can average above paper white; a display may dim against a low one.
        .max_frame_average_light_level(0.0)
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    #[test]
    fn the_frame_average_is_sent_as_unknown() {
        let m = super::metadata(1000.0, 0.05);
        assert_eq!(m.max_frame_average_light_level, 0.0);
        assert_eq!(m.max_content_light_level, 1000.0);
        assert_eq!(m.max_luminance, 1000.0);
        assert_eq!(m.min_luminance, 0.05);
    }
}
