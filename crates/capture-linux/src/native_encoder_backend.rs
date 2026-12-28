use capture::{
    EncoderBackendAvailability, EncoderBackendDescriptor, EncoderBackendFactory,
    EncoderBackendRuntimeReport,
};
use std::{
    collections::HashMap,
    env,
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};

use super::{LinuxDesktopSession, current_desktop_session, wayland_portal};

pub struct GstreamerLinuxEncoderBackend;

static GSTREAMER_LINUX_ENCODER_BACKEND: GstreamerLinuxEncoderBackend = GstreamerLinuxEncoderBackend;

const GPU_ENCODER_PROBE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GstreamerEncoderSupport {
    nvh264enc: bool,
    /// The encoder takes screen pixels as they are and converts them on the GPU.
    nvh264enc_bgrx: bool,
    vulkanh264enc: bool,
    vaapih264enc: bool,
    x264enc: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstreamerEncoderPlan {
    pub element_name: &'static str,
    pub label: String,
    pub input_format: &'static str,
    pub pre_encoder_elements: Vec<String>,
    pub property_args: Vec<String>,
}

pub fn backend() -> &'static dyn EncoderBackendFactory {
    &GSTREAMER_LINUX_ENCODER_BACKEND
}

impl EncoderBackendFactory for GstreamerLinuxEncoderBackend {
    fn descriptor(&self) -> EncoderBackendDescriptor {
        EncoderBackendDescriptor {
            id: "linux-gstreamer-encoder",
            label: "Linux GStreamer encoder",
        }
    }

    fn availability(&self) -> EncoderBackendAvailability {
        availability_for(
            &current_desktop_session(),
            wayland_portal::gstreamer_pipewire_support(),
        )
    }

    fn runtime_report(&self) -> EncoderBackendRuntimeReport {
        EncoderBackendRuntimeReport {
            summary: runtime_summary(),
            preferred_encoder_label: preferred_encoder_label(),
        }
    }
}

pub fn preferred_encoder_label() -> Option<String> {
    encoder_plan_for_quality("1080p / 30 fps").map(|plan| plan.label)
}

pub fn encoder_plan_for_quality(preset: &str) -> Option<GstreamerEncoderPlan> {
    encoder_plan_for_quality_with_support(preset, probe_encoder_support())
}

fn encoder_plan_for_quality_with_support(
    preset: &str,
    support: GstreamerEncoderSupport,
) -> Option<GstreamerEncoderPlan> {
    let bitrate = crate::gst_bitrate_for_quality(preset).to_string();
    let gop_size = crate::quality_settings(preset).2.to_string();

    if support.nvh264enc {
        return Some(GstreamerEncoderPlan {
            element_name: "nvh264enc",
            label: "NVENC H.264".to_string(),
            input_format: if support.nvh264enc_bgrx {
                "BGRx"
            } else {
                "NV12"
            },
            pre_encoder_elements: Vec::new(),
            property_args: vec![
                "preset=low-latency-hq".to_string(),
                "rc-mode=cbr".to_string(),
                format!("bitrate={bitrate}"),
                format!("gop-size={gop_size}"),
            ],
        });
    }

    if support.vulkanh264enc {
        return Some(GstreamerEncoderPlan {
            element_name: "vulkanh264enc",
            label: "Vulkan GPU H.264".to_string(),
            input_format: "NV12",
            pre_encoder_elements: vec!["vulkanupload".to_string()],
            property_args: vec![
                "rate-control=vbr".to_string(),
                format!("bitrate={bitrate}"),
                format!("idr-period={gop_size}"),
            ],
        });
    }

    if support.vaapih264enc {
        return Some(GstreamerEncoderPlan {
            element_name: "vaapih264enc",
            label: "VAAPI H.264".to_string(),
            input_format: "NV12",
            pre_encoder_elements: Vec::new(),
            property_args: vec![
                format!("bitrate={bitrate}"),
                format!("keyframe-period={gop_size}"),
            ],
        });
    }

    if support.x264enc {
        return Some(GstreamerEncoderPlan {
            element_name: "x264enc",
            label: "x264".to_string(),
            input_format: "I420",
            pre_encoder_elements: Vec::new(),
            property_args: vec![
                format!("speed-preset={}", crate::cpu_preset_for_quality(preset)),
                "tune=zerolatency".to_string(),
                format!("bitrate={bitrate}"),
                format!("key-int-max={gop_size}"),
            ],
        });
    }

    None
}

fn force_cpu_encoder_enabled() -> bool {
    env::var("RECORD_SCREEN_FORCE_CPU_ENCODER")
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes"
            )
        })
        .unwrap_or(false)
}

fn probe_encoder_support() -> GstreamerEncoderSupport {
    let x264enc = gst_inspect_available("x264enc");
    if force_cpu_encoder_enabled() {
        return GstreamerEncoderSupport {
            nvh264enc: false,
            nvh264enc_bgrx: false,
            vulkanh264enc: false,
            vaapih264enc: false,
            x264enc,
        };
    }

    let nvh264enc = gst_inspect_available("nvh264enc")
        && gst_gpu_encoder_runtime_verified("nvh264enc", &["nvh264enc"]);
    let vulkanh264enc = !nvh264enc
        && gst_inspect_available("vulkanh264enc")
        && gst_inspect_available("vulkanupload")
        && gst_gpu_encoder_runtime_verified(
            "vulkanh264enc",
            &[
                "vulkanupload",
                "!",
                "vulkanh264enc",
                "rate-control=vbr",
                "bitrate=2000",
                "idr-period=30",
            ],
        );
    let vaapih264enc = !nvh264enc
        && !vulkanh264enc
        && gst_inspect_available("vaapih264enc")
        && gst_gpu_encoder_runtime_verified("vaapih264enc", &["vaapih264enc"]);

    GstreamerEncoderSupport {
        nvh264enc,
        nvh264enc_bgrx: nvh264enc
            && gst_inspect("nvh264enc").is_some_and(|details| details.contains("BGRx")),
        vulkanh264enc,
        vaapih264enc,
        x264enc,
    }
}

fn gst_gpu_encoder_runtime_verified(cache_key: &str, encoder_chain: &[&str]) -> bool {
    static VERIFIED_CACHE: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    let cache = VERIFIED_CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    if let Ok(guard) = cache.lock() {
        if let Some(&verified) = guard.get(cache_key) {
            return verified;
        }
    }

    let mut args = vec![
        "videotestsrc",
        "num-buffers=1",
        "!",
        "video/x-raw,format=NV12,width=128,height=128,framerate=30/1",
        "!",
    ];
    args.extend_from_slice(encoder_chain);
    args.extend(["!", "fakesink"]);

    let verified = Command::new("gst-launch-1.0")
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|mut child| {
            let started_at = Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => return status.success(),
                    Ok(None) => {
                        if started_at.elapsed() >= GPU_ENCODER_PROBE_TIMEOUT {
                            let _ = child.kill();
                            let _ = child.wait();
                            return false;
                        }
                        thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return false;
                    }
                }
            }
        })
        .unwrap_or(false);

    if let Ok(mut guard) = cache.lock() {
        guard.insert(cache_key.to_string(), verified);
    }

    verified
}

pub fn runtime_summary() -> Option<String> {
    let mut parts = Vec::new();
    if gst_inspect_available("pipewiresrc") {
        parts.push("pipewiresrc available".to_string());
    }
    if gst_inspect_available("ximagesrc") {
        parts.push("ximagesrc available".to_string());
    }
    if let Some(encoder) = preferred_encoder_label() {
        parts.push(format!("preferred GStreamer encoder `{encoder}`"));
    }

    if parts.is_empty() {
        None
    } else {
        Some(format!(
            "Linux native encoder probing resolved {}.",
            parts.join(", ")
        ))
    }
}

pub fn preferred_aac_encoder_args() -> Option<Vec<String>> {
    if gst_inspect_available("voaacenc") {
        return Some(vec!["voaacenc".to_string(), "bitrate=192000".to_string()]);
    }
    if gst_inspect_available("avenc_aac") {
        return Some(vec!["avenc_aac".to_string(), "bitrate=192000".to_string()]);
    }
    if gst_inspect_available("fdkaacenc") {
        return Some(vec!["fdkaacenc".to_string(), "bitrate=192000".to_string()]);
    }
    if gst_inspect_available("faac") {
        return Some(vec!["faac".to_string(), "bitrate=192000".to_string()]);
    }
    None
}

pub(crate) fn gst_inspect_available(element: &str) -> bool {
    gst_inspect(element).is_some()
}

/// The `gst-inspect-1.0` description of an element, or `None` when it is not installed.
fn gst_inspect(element: &str) -> Option<String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    if let Ok(guard) = cache.lock() {
        if let Some(details) = guard.get(element) {
            return details.clone();
        }
    }

    let details = Command::new("gst-inspect-1.0")
        .arg(element)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned());

    if let Ok(mut guard) = cache.lock() {
        guard.insert(element.to_string(), details.clone());
    }

    details
}

pub(crate) fn availability_for(
    session: &LinuxDesktopSession,
    support: wayland_portal::PipeWireGstreamerSupport,
) -> EncoderBackendAvailability {
    match session {
        LinuxDesktopSession::WaylandOnly { wayland_display } => match support {
            wayland_portal::PipeWireGstreamerSupport::Available => {
                EncoderBackendAvailability::Available
            }
            wayland_portal::PipeWireGstreamerSupport::Missing => {
                EncoderBackendAvailability::Unavailable {
                    reason: format!(
                        "Wayland session {wayland_display} needs GStreamer PipeWire plugins such as `pipewiresrc`, `x264enc`, and `mp4mux` before the native encoder lane can run."
                    ),
                }
            }
            wayland_portal::PipeWireGstreamerSupport::Unknown => {
                EncoderBackendAvailability::Unavailable {
                    reason: format!(
                        "Wayland session {wayland_display} could not confirm the required GStreamer/PipeWire runtime for the native encoder lane."
                    ),
                }
            }
        },
        LinuxDesktopSession::X11 { .. } | LinuxDesktopSession::WaylandWithX11 { .. } => {
            if gst_inspect_available("ximagesrc")
                && gst_inspect_available("mp4mux")
                && encoder_plan_for_quality("1080p / 30 fps").is_some()
            {
                EncoderBackendAvailability::Available
            } else {
                EncoderBackendAvailability::Unavailable {
                    reason: "X11/XWayland native capture needs `ximagesrc`, `mp4mux`, and at least one usable native H.264 GStreamer encoder before the encoder lane can run.".to_string(),
                }
            }
        }
        LinuxDesktopSession::Headless => EncoderBackendAvailability::Unavailable {
            reason:
                "A desktop session is required before the Linux native encoder lane can be probed."
                    .to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GstreamerEncoderSupport, availability_for, encoder_plan_for_quality,
        encoder_plan_for_quality_with_support, preferred_encoder_label,
    };
    use crate::{LinuxDesktopSession, wayland_portal::PipeWireGstreamerSupport};
    use capture::EncoderBackendAvailability;

    #[test]
    fn preferred_encoder_label_uses_supported_known_values() {
        let label = preferred_encoder_label();
        assert!(
            label.is_none()
                || matches!(
                    label.as_deref(),
                    Some("VAAPI H.264")
                        | Some("Vulkan GPU H.264")
                        | Some("NVENC H.264")
                        | Some("x264")
                )
        );
    }

    #[test]
    fn pure_wayland_encoder_availability_can_be_available() {
        assert!(matches!(
            availability_for(
                &LinuxDesktopSession::WaylandOnly {
                    wayland_display: "wayland-0".to_string()
                },
                PipeWireGstreamerSupport::Available
            ),
            EncoderBackendAvailability::Available
        ));
    }

    #[test]
    fn encoder_plan_label_matches_supported_known_values() {
        let plan = encoder_plan_for_quality("1080p / 60 fps");
        assert!(
            plan.is_none()
                || matches!(
                    plan.as_ref().map(|plan| plan.label.as_str()),
                    Some("NVENC H.264")
                        | Some("Vulkan GPU H.264")
                        | Some("x264")
                        | Some("VAAPI H.264")
                )
        );
    }

    #[test]
    fn prefers_gpu_vulkan_encoder_when_verified_and_falls_back_to_x264() {
        let vulkan_plan = encoder_plan_for_quality_with_support(
            "1080p / 30 fps",
            GstreamerEncoderSupport {
                nvh264enc: false,
                nvh264enc_bgrx: false,
                vulkanh264enc: true,
                vaapih264enc: false,
                x264enc: true,
            },
        )
        .expect("expected Vulkan GPU encoder plan");

        assert_eq!(vulkan_plan.element_name, "vulkanh264enc");
        assert_eq!(vulkan_plan.label, "Vulkan GPU H.264");
        assert_eq!(vulkan_plan.input_format, "NV12");
        assert_eq!(vulkan_plan.pre_encoder_elements, vec!["vulkanupload"]);

        let cpu_plan = encoder_plan_for_quality_with_support(
            "1080p / 30 fps",
            GstreamerEncoderSupport {
                nvh264enc: false,
                nvh264enc_bgrx: false,
                vulkanh264enc: false,
                vaapih264enc: false,
                x264enc: true,
            },
        )
        .expect("expected CPU x264 fallback plan");

        assert_eq!(cpu_plan.element_name, "x264enc");
        assert_eq!(cpu_plan.input_format, "I420");
        assert!(cpu_plan.pre_encoder_elements.is_empty());
    }

    #[test]
    fn nvenc_takes_screen_pixels_only_when_the_encoder_lists_them() {
        let input_format = |nvh264enc_bgrx| {
            encoder_plan_for_quality_with_support(
                "1080p / 30 fps",
                GstreamerEncoderSupport {
                    nvh264enc: true,
                    nvh264enc_bgrx,
                    vulkanh264enc: false,
                    vaapih264enc: false,
                    x264enc: true,
                },
            )
            .expect("expected an NVENC plan")
            .input_format
        };

        assert_eq!(input_format(true), "BGRx");
        assert_eq!(input_format(false), "NV12");
    }
}
