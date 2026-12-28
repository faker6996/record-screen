use std::{
    sync::atomic::{AtomicBool, Ordering},
    sync::{Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use capture::{AudioInputOption, CaptureTargetOption};

const DEVICE_DISCOVERY_TTL: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub struct DeviceDiscoverySnapshot {
    pub capture_targets: Vec<CaptureTargetOption>,
    pub audio_inputs: Vec<AudioInputOption>,
}

#[derive(Clone)]
struct CachedDeviceDiscovery {
    snapshot: DeviceDiscoverySnapshot,
    refreshed_at: Instant,
}

fn cache() -> &'static Mutex<Option<CachedDeviceDiscovery>> {
    static CACHE: OnceLock<Mutex<Option<CachedDeviceDiscovery>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn refresh_in_flight() -> &'static AtomicBool {
    static REFRESH_IN_FLIGHT: OnceLock<AtomicBool> = OnceLock::new();
    REFRESH_IN_FLIGHT.get_or_init(|| AtomicBool::new(false))
}

pub fn initial_snapshot() -> DeviceDiscoverySnapshot {
    {
        let cache = cache()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = cache.as_ref() {
            return entry.snapshot.clone();
        }
    }

    schedule_background_refresh();
    default_snapshot()
}

pub fn current_snapshot() -> DeviceDiscoverySnapshot {
    load_snapshot(false)
}

pub fn refreshed_snapshot() -> DeviceDiscoverySnapshot {
    load_snapshot(true)
}

fn load_snapshot(force_refresh: bool) -> DeviceDiscoverySnapshot {
    let cache_guard = cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if !force_refresh {
        if let Some(entry) = cache_guard.as_ref() {
            let snapshot = entry.snapshot.clone();
            let is_stale = entry.refreshed_at.elapsed() >= DEVICE_DISCOVERY_TTL;
            drop(cache_guard);
            if is_stale {
                schedule_background_refresh();
            }
            return snapshot;
        }
    }

    drop(cache_guard);
    scan()
}

/// Scans the devices, or shares the result of a scan that another caller finished meanwhile: the
/// launcher asks for the displays and the microphones at the same moment.
fn scan() -> DeviceDiscoverySnapshot {
    static SCAN: Mutex<()> = Mutex::new(());

    let requested_at = Instant::now();
    let _scan = SCAN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(entry) = cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .filter(|entry| entry.refreshed_at >= requested_at)
    {
        return entry.snapshot.clone();
    }

    let snapshot = discover_devices();
    *cache().lock().unwrap_or_else(PoisonError::into_inner) = Some(CachedDeviceDiscovery {
        snapshot: snapshot.clone(),
        refreshed_at: Instant::now(),
    });
    snapshot
}

fn schedule_background_refresh() {
    if refresh_in_flight()
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    std::thread::spawn(|| {
        scan();
        refresh_in_flight().store(false, Ordering::Release);
    });
}

fn default_snapshot() -> DeviceDiscoverySnapshot {
    DeviceDiscoverySnapshot {
        capture_targets: vec![capture::full_desktop_target()],
        audio_inputs: vec![capture::default_audio_input()],
    }
}

#[cfg(target_os = "macos")]
fn discover_devices() -> DeviceDiscoverySnapshot {
    let (capture_targets, audio_inputs) = capture_macos::list_device_options();
    DeviceDiscoverySnapshot {
        capture_targets,
        audio_inputs,
    }
}

#[cfg(target_os = "linux")]
fn discover_devices() -> DeviceDiscoverySnapshot {
    DeviceDiscoverySnapshot {
        capture_targets: capture_linux::list_capture_targets(),
        audio_inputs: capture_linux::list_audio_inputs(),
    }
}

#[cfg(target_os = "windows")]
fn discover_devices() -> DeviceDiscoverySnapshot {
    DeviceDiscoverySnapshot {
        capture_targets: capture_windows::list_capture_targets(),
        audio_inputs: capture_windows::list_audio_inputs(),
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn discover_devices() -> DeviceDiscoverySnapshot {
    default_snapshot()
}
