#[derive(Debug, Clone)]
pub struct CaptureCapabilities {
    pub supports_custom_region: bool,
    pub custom_region_note: String,
    pub supports_system_audio: bool,
    pub system_audio_note: String,
}

/// Much cheaper than [`current_capture_capabilities`], which also looks for audio devices.
pub fn supports_custom_region() -> bool {
    #[cfg(target_os = "macos")]
    return capture_macos::custom_region_support_summary().0;
    #[cfg(target_os = "windows")]
    return capture_windows::custom_region_support_summary().0;
    #[cfg(target_os = "linux")]
    return capture_linux::custom_region_support_summary().0;
    #[allow(unreachable_code)]
    false
}

pub fn current_capture_capabilities() -> CaptureCapabilities {
    #[cfg(target_os = "macos")]
    {
        let (supports_custom_region, custom_region_note) =
            capture_macos::custom_region_support_summary();
        let (supports_system_audio, system_audio_note) =
            capture_macos::system_audio_support_summary();
        return CaptureCapabilities {
            supports_custom_region,
            custom_region_note,
            supports_system_audio,
            system_audio_note,
        };
    }

    #[cfg(target_os = "windows")]
    {
        let (supports_custom_region, custom_region_note) =
            capture_windows::custom_region_support_summary();
        let (supports_system_audio, system_audio_note) =
            capture_windows::system_audio_support_summary();

        return CaptureCapabilities {
            supports_custom_region,
            custom_region_note,
            supports_system_audio,
            system_audio_note,
        };
    }

    #[cfg(target_os = "linux")]
    {
        let (supports_custom_region, custom_region_note) =
            capture_linux::custom_region_support_summary();
        let (supports_system_audio, system_audio_note) =
            capture_linux::system_audio_support_summary();

        return CaptureCapabilities {
            supports_custom_region,
            custom_region_note,
            supports_system_audio,
            system_audio_note,
        };
    }

    #[allow(unreachable_code)]
    CaptureCapabilities {
        supports_custom_region: false,
        custom_region_note: "This platform does not have a recording backend.".to_string(),
        supports_system_audio: false,
        system_audio_note: "This platform does not have a recording backend.".to_string(),
    }
}
