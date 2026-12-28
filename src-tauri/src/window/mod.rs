use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

#[cfg(target_os = "linux")]
use std::sync::mpsc;

use app_core::{RecorderSnapshot, RecorderStatus};
use tauri::{
    AppHandle, Emitter, Error as TauriError, LogicalUnit, Manager, PhysicalPosition, PhysicalSize,
    PixelUnit, Position, Size, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowSizeConstraints,
};

use crate::{emit_recorder_state, runtime_log, with_core};

pub const MAIN_WINDOW_LABEL: &str = "main";
pub const HUD_WINDOW_LABEL: &str = "hud";
pub const REGION_SELECTOR_WINDOW_LABEL: &str = "region-selector";
pub const TARGET_PREVIEW_WINDOW_LABEL: &str = "target-preview";
const HUD_DEFAULT_WIDTH: u32 = 294;
const HUD_DEFAULT_HEIGHT: u32 = 62;
const HUD_MARGIN_PX: i32 = 24;

const IDLE_CHECK_INTERVAL: Duration = Duration::from_secs(30);

static TARGET_PREVIEW_SEQUENCE: AtomicU64 = AtomicU64::new(0);
/// Held while the launcher or the HUD is created or released. The main thread must not wait for it.
static CREATING_WINDOW: Mutex<()> = Mutex::new(());
static IS_HUD_WANTED: AtomicBool = AtomicBool::new(false);

/// Belongs to the current launcher window.
#[cfg(target_os = "linux")]
static EXPORTED_PORTAL_PARENT_WINDOW: Mutex<Option<String>> = Mutex::new(None);

#[cfg(target_os = "linux")]
fn forget_portal_parent_window() {
    *EXPORTED_PORTAL_PARENT_WINDOW
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = None;
}

struct RegionSelectorContext {
    origin_x: i32,
    origin_y: i32,
    width: u32,
    height: u32,
    scale_factor: f64,
    capture_target_id: String,
    initial_region: Option<RegionSelectorInitialRegion>,
    /// See `DesktopSpan::displays_from`; empty when the selector covers a single monitor.
    displays: serde_json::Value,
}

struct RegionSelectorInitialRegion {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

pub(crate) fn surface_initialization_script(surface: &str) -> String {
    format!(
        "window.__RECORD_SCREEN_SURFACE__ = '{surface}'; window.__RECORD_SCREEN_PLATFORM__ = '{}';",
        crate::bootstrap::platform_name(),
    )
}

fn hud_size_constraints() -> WindowSizeConstraints {
    WindowSizeConstraints {
        min_width: Some(PixelUnit::new(LogicalUnit::new(f64::from(
            HUD_DEFAULT_WIDTH,
        )))),
        min_height: Some(PixelUnit::new(LogicalUnit::new(f64::from(
            HUD_DEFAULT_HEIGHT,
        )))),
        max_width: Some(PixelUnit::new(LogicalUnit::new(f64::from(
            HUD_DEFAULT_WIDTH,
        )))),
        max_height: Some(PixelUnit::new(LogicalUnit::new(f64::from(
            HUD_DEFAULT_HEIGHT,
        )))),
    }
}

#[cfg(target_os = "linux")]
fn force_linux_hud_window_size(window: &tauri::WebviewWindow) -> Result<(), String> {
    use gtk::prelude::{GtkWindowExt, WidgetExt};

    let window_for_main_thread = window.clone();
    window
        .run_on_main_thread(move || {
            if let Ok(gtk_window) = window_for_main_thread.gtk_window() {
                gtk_window.set_default_size(HUD_DEFAULT_WIDTH as i32, HUD_DEFAULT_HEIGHT as i32);
                gtk_window.set_size_request(HUD_DEFAULT_WIDTH as i32, HUD_DEFAULT_HEIGHT as i32);
                gtk_window.resize(HUD_DEFAULT_WIDTH as i32, HUD_DEFAULT_HEIGHT as i32);
            }
        })
        .map_err(|error| error.to_string())
}

/// Makes the next fullscreen request cover every monitor instead of the current one.
#[cfg(target_os = "linux")]
pub(crate) fn use_fullscreen_on_all_monitors(window: &tauri::WebviewWindow) -> Result<(), String> {
    use gtk::prelude::WidgetExt;

    let window_for_main_thread = window.clone();
    let (done, is_done) = std::sync::mpsc::sync_channel(1);
    window
        .run_on_main_thread(move || {
            if let Ok(gtk_window) = window_for_main_thread.gtk_window() {
                gtk_window.realize();
                if let Some(gdk_window) = gtk_window.window() {
                    gdk_window.set_fullscreen_mode(gtk::gdk::FullscreenMode::AllMonitors);
                }
            }
            let _ = done.send(());
        })
        .map_err(|error| error.to_string())?;
    is_done.recv().map_err(|error| error.to_string())
}

/// Shows the launcher. A missing one is created in the background, because creating a window from
/// an event handler can deadlock on Windows.
pub fn focus_launcher(app: &AppHandle) -> Result<(), String> {
    if let Some(launcher) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        return present_launcher(&launcher);
    }
    let app = app.clone();
    thread::spawn(move || {
        if let Err(error) = open_launcher(&app) {
            runtime_log::log_runtime_error(&format!("unable to open the launcher: {error}"));
        }
    });
    Ok(())
}

/// Shows the launcher and returns once it exists. Not for event handlers, see [`focus_launcher`].
pub fn open_launcher(app: &AppHandle) -> Result<(), String> {
    {
        let _creating = CREATING_WINDOW
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if app.get_webview_window(MAIN_WINDOW_LABEL).is_none() {
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|config| config.label == MAIN_WINDOW_LABEL)
                .ok_or_else(|| "the launcher is not configured".to_string())?;
            WebviewWindowBuilder::from_config(app, config)
                .and_then(WebviewWindowBuilder::build)
                .map_err(|error| error.to_string())?;
            schedule_hud_window_prewarm(app);
        }
    }
    let launcher = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "the launcher is not available".to_string())?;
    present_launcher(&launcher)
}

fn present_launcher(launcher: &WebviewWindow) -> Result<(), String> {
    if launcher.is_minimized().map_err(|error| error.to_string())? {
        launcher.unminimize().map_err(|error| error.to_string())?;
    }
    launcher.show().map_err(|error| error.to_string())?;
    launcher.set_focus().map_err(|error| error.to_string())
}

/// Each hidden window keeps a web process of about 80 MB alive, which matters for an app that
/// waits in the tray all day. They are created again when needed.
pub fn release_windows_when_idle(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        let mut was_idle = false;
        loop {
            thread::sleep(IDLE_CHECK_INTERVAL);
            let is_idle = has_only_hidden_windows(&app);
            // Two checks in a row: the user may only have closed the launcher for a moment.
            if is_idle && was_idle {
                let app_for_main_thread = app.clone();
                let _ = app.run_on_main_thread(move || release_windows(&app_for_main_thread));
            }
            was_idle = is_idle;
        }
    });
}

fn has_only_hidden_windows(app: &AppHandle) -> bool {
    let is_recorder_idle = with_core(app, |core| core.recorder_status())
        .is_ok_and(|status| matches!(status, RecorderStatus::Idle));
    let windows = app.webview_windows();
    is_recorder_idle
        && !windows.is_empty()
        && !crate::screenshot::is_active(app)
        && windows
            .values()
            .all(|window| !window.is_visible().unwrap_or(true))
}

/// Runs on the main thread, so that no window can be shown halfway through.
fn release_windows(app: &AppHandle) {
    // Whoever creates a window waits for this thread, so waiting for them here would hang the app.
    let Ok(_creating) = CREATING_WINDOW.try_lock() else {
        return;
    };
    // The launcher may have been opened since the check.
    if !has_only_hidden_windows(app) {
        return;
    }
    let _ = crate::mic_check::stop_mic_check(app);
    #[cfg(target_os = "linux")]
    forget_portal_parent_window();
    crate::launcher_closed(app);
    for window in app.webview_windows().values() {
        let _ = window.destroy();
    }
    runtime_log::log_runtime_info("released the hidden windows");
}

#[cfg(target_os = "linux")]
pub fn portal_parent_window_handle(app: &AppHandle) -> Option<String> {
    let has_wayland = std::env::var_os("WAYLAND_DISPLAY")
        .is_some_and(|value| !value.to_string_lossy().trim().is_empty());
    let has_x11 =
        std::env::var_os("DISPLAY").is_some_and(|value| !value.to_string_lossy().trim().is_empty());
    if !has_wayland || has_x11 {
        return None;
    }

    let handle = {
        let mut exported = EXPORTED_PORTAL_PARENT_WINDOW
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if exported.is_none() {
            *exported = export_wayland_parent_window_handle(app).ok().flatten();
        }
        exported.clone()
    };
    if let Some(handle) = &handle {
        eprintln!("[wayland-parent] exported parent window handle: {handle}");
    } else {
        eprintln!("[wayland-parent] no exported parent window handle was available");
    }
    handle
}

#[cfg(not(target_os = "linux"))]
pub fn portal_parent_window_handle(_app: &AppHandle) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
fn export_wayland_parent_window_handle(app: &AppHandle) -> Result<Option<String>, String> {
    use glib::translate::ToGlibPtr;
    use gtk::prelude::WidgetExt;
    use std::{
        ffi::CStr,
        os::raw::{c_char, c_void},
    };

    unsafe extern "C" fn on_exported_handle(
        _window: *mut gdk_wayland_sys::GdkWaylandWindow,
        handle: *const c_char,
        user_data: *mut c_void,
    ) {
        let sender = unsafe { &*(user_data as *const mpsc::SyncSender<Result<String, String>>) };
        let result = if handle.is_null() {
            Err("Wayland exported-handle callback returned a null handle".to_string())
        } else {
            let handle = unsafe { CStr::from_ptr(handle) }
                .to_string_lossy()
                .into_owned();
            Ok(format!("wayland:{handle}"))
        };
        let _ = sender.send(result);
    }

    unsafe extern "C" fn drop_export_sender(user_data: *mut c_void) {
        unsafe {
            drop(Box::<mpsc::SyncSender<Result<String, String>>>::from_raw(
                user_data as *mut _,
            ));
        }
    }

    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window is not available".to_string())?;
    let window_for_main_thread = window.clone();
    let (result_tx, result_rx) = mpsc::sync_channel(1);

    window
        .run_on_main_thread(move || {
            let result = (|| -> Result<Option<String>, String> {
                let gtk_window = window_for_main_thread
                    .gtk_window()
                    .map_err(|error| error.to_string())?;
                let Some(gdk_window) = gtk_window.window() else {
                    return Err("main GTK window is not realized yet".to_string());
                };
                let (handle_tx, handle_rx) = mpsc::sync_channel(1);
                let gdk_window_ptr: *mut gtk::gdk::ffi::GdkWindow = gdk_window.to_glib_none().0;

                let sender_ptr = Box::into_raw(Box::new(handle_tx)) as *mut c_void;
                let exported = unsafe {
                    gdk_wayland_sys::gdk_wayland_window_export_handle(
                        gdk_window_ptr.cast(),
                        Some(on_exported_handle),
                        sender_ptr,
                        Some(drop_export_sender),
                    )
                };
                if exported == 0 {
                    unsafe {
                        drop_export_sender(sender_ptr);
                    }
                    return Ok(None);
                }

                let main_context = glib::MainContext::default();
                let started_at = std::time::Instant::now();
                loop {
                    match handle_rx.try_recv() {
                        Ok(Ok(handle)) => return Ok(Some(handle)),
                        Ok(Err(error)) => return Err(error),
                        Err(mpsc::TryRecvError::Empty) => {
                            if started_at.elapsed() >= Duration::from_secs(2) {
                                unsafe {
                                    gdk_wayland_sys::gdk_wayland_window_unexport_handle(
                                        gdk_window_ptr.cast(),
                                    );
                                }
                                return Err(
                                    "timed out while exporting the Wayland parent window handle"
                                        .to_string(),
                                );
                            }
                            main_context.iteration(true);
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            unsafe {
                                gdk_wayland_sys::gdk_wayland_window_unexport_handle(
                                    gdk_window_ptr.cast(),
                                );
                            }
                            return Err(
                                "the Wayland exported-handle callback disconnected unexpectedly"
                                    .to_string(),
                            );
                        }
                    }
                }
            })();

            let _ = result_tx.send(result);
        })
        .map_err(|error| error.to_string())?;

    match result_rx.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(handle)) => Ok(handle),
        Ok(Err(error)) => Err(error),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            Err("timed out while waiting to export the Wayland parent window handle".to_string())
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err("the main-thread Wayland handle exporter disconnected unexpectedly".to_string())
        }
    }
}

fn ensure_hud_window(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(HUD_WINDOW_LABEL).is_some() {
        return Ok(());
    }

    let mut builder =
        WebviewWindowBuilder::new(app, HUD_WINDOW_LABEL, WebviewUrl::App("index.html".into()))
            .title("Record Screen HUD")
            .initialization_script(&surface_initialization_script("hud"))
            .inner_size(294.0, 62.0)
            .min_inner_size(264.0, 56.0)
            .max_inner_size(294.0, 62.0)
            .visible(false)
            .resizable(false)
            .always_on_top(true)
            .decorations(false)
            .skip_taskbar(true)
            .shadow(false)
            .transparent(true);

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder
            .icon(icon)
            .map_err(|error: TauriError| error.to_string())?;
    }

    builder
        .build()
        .map_err(|error: TauriError| error.to_string())?;
    Ok(())
}

/// Opening the launcher usually comes before a recording, which then shows its HUD at once.
fn schedule_hud_window_prewarm(app: &AppHandle) {
    let should_prewarm =
        with_core(app, |core| core.settings().show_hud_during_recording).unwrap_or(true);
    if !should_prewarm {
        return;
    }

    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(900));
        let _creating = CREATING_WINDOW
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = ensure_hud_window(&app) {
            runtime_log::log_runtime_error(&format!("unable to prewarm HUD window: {error}"));
        }
    });
}

fn position_hud_window(app: &AppHandle, window: &tauri::WebviewWindow) -> Result<(), String> {
    let monitor = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .and_then(|main_window| main_window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
        .ok_or_else(|| "no monitor is available for HUD placement".to_string())?;

    let hud_size = window
        .outer_size()
        .unwrap_or(PhysicalSize::new(HUD_DEFAULT_WIDTH, HUD_DEFAULT_HEIGHT));
    let monitor_size = monitor.size();
    let monitor_position = monitor.position();
    let x = monitor_position.x + monitor_size.width as i32 - hud_size.width as i32 - HUD_MARGIN_PX;
    let y = monitor_position.y + HUD_MARGIN_PX;

    window
        .set_position(Position::Physical(PhysicalPosition::new(
            x.max(monitor_position.x),
            y,
        )))
        .map_err(|error| error.to_string())
}

/// A region belongs to a display. Starting from a window means "the display we are on".
fn region_display_target_id(target_id: &str) -> String {
    if target_id.starts_with("window:") {
        capture::FULL_DESKTOP_TARGET_ID.to_string()
    } else {
        target_id.to_string()
    }
}

/// A selector across all monitors. The region is then stored relative to the whole desktop.
#[cfg(target_os = "linux")]
fn spanning_region_selector_context(
    app: &AppHandle,
    main_window: &tauri::WebviewWindow,
    settings: &storage::AppSettings,
) -> Option<RegionSelectorContext> {
    let span = crate::desktop_span::of(&crate::desktop_span::monitor_areas(app).ok()?)?;
    let bounds = span.bounds;
    let scale_factor = bounds.scale_factor.max(1.0);
    let initial_region = (settings.capture_target_id == capture::CUSTOM_REGION_TARGET_ID)
        .then(|| {
            capture_linux::preview_target_bounds_with_origin(
                &settings.capture_target_id,
                settings.region_x,
                settings.region_y,
                settings.region_width,
                settings.region_height,
                &settings.region_source_capture_target_id,
                settings.region_source_origin_x,
                settings.region_source_origin_y,
            )
            .ok()
        })
        .flatten()
        .map(|(x, y, width, height)| RegionSelectorInitialRegion {
            left: f64::from(x - bounds.x) / scale_factor,
            top: f64::from(y - bounds.y) / scale_factor,
            width: f64::from(width) / scale_factor,
            height: f64::from(height) / scale_factor,
        })
        .filter(|region| {
            region.left >= 0.0
                && region.top >= 0.0
                && region.left + region.width <= f64::from(bounds.width) / scale_factor
                && region.top + region.height <= f64::from(bounds.height) / scale_factor
        });
    let launcher = main_window.outer_position().unwrap_or_default();
    let launcher_size = main_window.outer_size().unwrap_or_default();
    let displays = span.displays_from(
        f64::from(launcher.x) + f64::from(launcher_size.width) / 2.0,
        f64::from(launcher.y) + f64::from(launcher_size.height) / 2.0,
    );

    Some(RegionSelectorContext {
        origin_x: bounds.x,
        origin_y: bounds.y,
        width: bounds.width,
        height: bounds.height,
        scale_factor: bounds.scale_factor,
        capture_target_id: capture::FULL_DESKTOP_TARGET_ID.to_string(),
        initial_region,
        displays,
    })
}

fn region_selector_context(app: &AppHandle) -> Result<RegionSelectorContext, String> {
    let main_window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window is not available".to_string())?;
    let settings = with_core(app, |core| core.settings())?;
    #[cfg(target_os = "linux")]
    if let Some(context) = spanning_region_selector_context(app, &main_window, &settings) {
        return Ok(context);
    }
    let preferred_target_id = region_display_target_id(
        if settings.capture_target_id == capture::CUSTOM_REGION_TARGET_ID {
            &settings.region_source_capture_target_id
        } else {
            &settings.capture_target_id
        },
    );
    let capture_target_id = if preferred_target_id == capture::FULL_DESKTOP_TARGET_ID {
        let monitor = main_window
            .current_monitor()
            .map_err(|error| error.to_string())?
            .and_then(|current_monitor| {
                region_selector_monitor_for_target(app, &preferred_target_id)
                    .or(Some(current_monitor))
            })
            .or_else(|| region_selector_monitor_for_target(app, &preferred_target_id))
            .or_else(|| app.primary_monitor().ok().flatten())
            .ok_or_else(|| "no active monitor is available for region selection".to_string())?;
        current_monitor_capture_target_id(app, &monitor)
    } else {
        preferred_target_id.clone()
    };
    #[cfg(target_os = "macos")]
    if let Some((origin_x, origin_y, width, height, scale_factor_milli)) =
        capture_macos::logical_target_display_context(&capture_target_id)
    {
        let scale_factor = (f64::from(scale_factor_milli.max(1)) / 1000.0).max(1.0);
        let initial_region = if settings.capture_target_id == capture::CUSTOM_REGION_TARGET_ID
            && settings.region_source_capture_target_id == capture_target_id
        {
            let left = f64::from(settings.region_x) / scale_factor;
            let top = f64::from(settings.region_y) / scale_factor;
            let width_points = f64::from(settings.region_width.max(64)) / scale_factor;
            let height_points = f64::from(settings.region_height.max(64)) / scale_factor;

            let clamped_left = left.clamp(0.0, f64::from(width.saturating_sub(64)));
            let clamped_top = top.clamp(0.0, f64::from(height.saturating_sub(64)));
            let max_width = (f64::from(width) - clamped_left).max(64.0);
            let max_height = (f64::from(height) - clamped_top).max(64.0);

            Some(RegionSelectorInitialRegion {
                left: clamped_left,
                top: clamped_top,
                width: width_points.clamp(64.0, max_width),
                height: height_points.clamp(64.0, max_height),
            })
        } else {
            None
        };

        return Ok(RegionSelectorContext {
            origin_x: origin_x,
            origin_y: origin_y,
            width,
            height,
            scale_factor,
            capture_target_id,
            initial_region,
            displays: serde_json::json!([]),
        });
    }

    let monitor = main_window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .and_then(|current_monitor| {
            region_selector_monitor_for_target(app, &preferred_target_id).or(Some(current_monitor))
        })
        .or_else(|| region_selector_monitor_for_target(app, &preferred_target_id))
        .or_else(|| app.primary_monitor().ok().flatten())
        .ok_or_else(|| "no active monitor is available for region selection".to_string())?;
    let size = monitor.size();
    let position = monitor.position();
    let initial_region = if settings.capture_target_id == capture::CUSTOM_REGION_TARGET_ID
        && settings.region_source_capture_target_id == capture_target_id
    {
        let scale_factor = monitor.scale_factor().max(1.0);
        let left = f64::from(settings.region_x) / scale_factor;
        let top = f64::from(settings.region_y) / scale_factor;
        let width = f64::from(settings.region_width.max(64)) / scale_factor;
        let height = f64::from(settings.region_height.max(64)) / scale_factor;

        let clamped_left = left.clamp(0.0, f64::from(size.width.saturating_sub(64)));
        let clamped_top = top.clamp(0.0, f64::from(size.height.saturating_sub(64)));
        let max_width = (f64::from(size.width) - clamped_left).max(64.0);
        let max_height = (f64::from(size.height) - clamped_top).max(64.0);

        Some(RegionSelectorInitialRegion {
            left: clamped_left,
            top: clamped_top,
            width: width.clamp(64.0, max_width),
            height: height.clamp(64.0, max_height),
        })
    } else {
        None
    };

    Ok(RegionSelectorContext {
        origin_x: position.x,
        origin_y: position.y,
        width: size.width,
        height: size.height,
        scale_factor: monitor.scale_factor(),
        capture_target_id,
        initial_region,
        displays: serde_json::json!([]),
    })
}

fn region_selector_init_script(context: &RegionSelectorContext) -> String {
    let initial_region = context.initial_region.as_ref().map(|region| {
        serde_json::json!({
            "left": region.left,
            "top": region.top,
            "width": region.width,
            "height": region.height,
        })
    });
    format!(
        "window.__RECORD_SCREEN_SURFACE__ = 'region-selector'; window.__RECORD_SCREEN_PLATFORM__ = '{}'; window.__RECORD_SCREEN_SELECTOR_CONTEXT__ = {{ originX: {}, originY: {}, width: {}, height: {}, scaleFactor: {}, captureTargetId: {:?}, initialRegion: {}, displays: {} }}; window.dispatchEvent(new Event('record-screen:region-selector-context'));",
        crate::bootstrap::platform_name(),
        context.origin_x,
        context.origin_y,
        context.width,
        context.height,
        context.scale_factor,
        context.capture_target_id,
        initial_region.unwrap_or(serde_json::Value::Null),
        context.displays,
    )
}

#[cfg(target_os = "macos")]
fn current_monitor_capture_target_id(_app: &AppHandle, monitor: &tauri::Monitor) -> String {
    capture_macos::list_capture_targets()
        .into_iter()
        .filter(|target| {
            target.id != capture::FULL_DESKTOP_TARGET_ID
                && target.id != capture::CUSTOM_REGION_TARGET_ID
        })
        .find(|target| {
            let Some((x, y, width, height)) =
                capture_macos::logical_preview_target_bounds(&target.id)
            else {
                return false;
            };
            monitor.position().x == x
                && monitor.position().y == y
                && monitor.size().width == width
                && monitor.size().height == height
        })
        .map(|target| target.id)
        .unwrap_or_else(|| capture::FULL_DESKTOP_TARGET_ID.to_string())
}

#[cfg(target_os = "macos")]
fn region_selector_monitor_for_target(
    app: &AppHandle,
    capture_target_id: &str,
) -> Option<tauri::Monitor> {
    if capture_target_id == capture::FULL_DESKTOP_TARGET_ID
        || capture_target_id == capture::CUSTOM_REGION_TARGET_ID
    {
        return None;
    }

    let (target_x, target_y, target_width, target_height) =
        capture_macos::logical_preview_target_bounds(capture_target_id)?;

    app.available_monitors().ok()?.into_iter().find(|monitor| {
        let size = monitor.size();
        let position = monitor.position();
        position.x == target_x
            && position.y == target_y
            && size.width == target_width
            && size.height == target_height
    })
}

#[cfg(target_os = "linux")]
fn current_monitor_capture_target_id(_app: &AppHandle, monitor: &tauri::Monitor) -> String {
    capture_linux::list_capture_targets()
        .into_iter()
        .filter(|target| target.id.starts_with("monitor:"))
        .find(|target| {
            let Some((x, y, width, height)) = capture_linux::monitor_target_bounds(&target.id)
            else {
                return false;
            };
            monitor.position().x == x
                && monitor.position().y == y
                && monitor.size().width == width
                && monitor.size().height == height
        })
        .map(|target| target.id)
        .unwrap_or_else(|| capture::FULL_DESKTOP_TARGET_ID.to_string())
}

#[cfg(target_os = "linux")]
fn region_selector_monitor_for_target(
    app: &AppHandle,
    capture_target_id: &str,
) -> Option<tauri::Monitor> {
    let (target_x, target_y, target_width, target_height) =
        capture_linux::monitor_target_bounds(capture_target_id)?;

    app.available_monitors().ok()?.into_iter().find(|monitor| {
        let size = monitor.size();
        let position = monitor.position();
        position.x == target_x
            && position.y == target_y
            && size.width == target_width
            && size.height == target_height
    })
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn region_selector_monitor_for_target(
    _app: &AppHandle,
    _capture_target_id: &str,
) -> Option<tauri::Monitor> {
    None
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn current_monitor_capture_target_id(_app: &AppHandle, _monitor: &tauri::Monitor) -> String {
    capture::FULL_DESKTOP_TARGET_ID.to_string()
}

pub fn show_region_selector(app: &AppHandle) -> Result<(), String> {
    let context = region_selector_context(app)?;
    let init_script = region_selector_init_script(&context);
    let logical_width = context.width as f64 / context.scale_factor.max(1.0);
    let logical_height = context.height as f64 / context.scale_factor.max(1.0);
    let logical_x = context.origin_x as f64 / context.scale_factor.max(1.0);
    let logical_y = context.origin_y as f64 / context.scale_factor.max(1.0);

    if let Some(window) = app.get_webview_window(REGION_SELECTOR_WINDOW_LABEL) {
        let _ = window.eval(&init_script);
        #[cfg(target_os = "macos")]
        {
            window
                .set_size(Size::Logical(tauri::LogicalSize::new(
                    logical_width.max(64.0),
                    logical_height.max(64.0),
                )))
                .map_err(|error| error.to_string())?;
            window
                .set_position(Position::Logical(tauri::LogicalPosition::new(
                    logical_x, logical_y,
                )))
                .map_err(|error| error.to_string())?;
        }
        #[cfg(not(target_os = "macos"))]
        window
            .set_size(Size::Physical(PhysicalSize::new(
                context.width.max(64),
                context.height.max(64),
            )))
            .map_err(|error| error.to_string())?;
        #[cfg(not(target_os = "macos"))]
        window
            .set_position(Position::Physical(PhysicalPosition::new(
                context.origin_x,
                context.origin_y,
            )))
            .map_err(|error| error.to_string())?;
        if window.is_minimized().map_err(|error| error.to_string())? {
            window.unminimize().map_err(|error| error.to_string())?;
        }
        return present_region_selector(&window, &context);
    }

    let mut builder = WebviewWindowBuilder::new(
        app,
        REGION_SELECTOR_WINDOW_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title("Record Screen Region Selector")
    .initialization_script(&init_script)
    .inner_size(logical_width, logical_height)
    .position(logical_x, logical_y)
    // X11 window managers frame a window that is mapped before its "no decorations" hint
    // arrives, and leave it shifted by that frame. On Linux it is shown further down.
    .visible(!cfg!(target_os = "linux"))
    .focused(true)
    .resizable(false)
    .always_on_top(true)
    .decorations(false)
    .skip_taskbar(true)
    .shadow(false)
    .transparent(true);

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder
            .icon(icon)
            .map_err(|error: TauriError| error.to_string())?;
    }

    let window = builder
        .build()
        .map_err(|error: TauriError| error.to_string())?;
    if cfg!(target_os = "linux") {
        window
            .set_position(Position::Physical(PhysicalPosition::new(
                context.origin_x,
                context.origin_y,
            )))
            .map_err(|error| error.to_string())?;
        present_region_selector(&window, &context)?;
    }
    Ok(())
}

fn present_region_selector(
    window: &tauri::WebviewWindow,
    context: &RegionSelectorContext,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let spans_monitors = context
        .displays
        .as_array()
        .is_some_and(|displays| !displays.is_empty());
    #[cfg(target_os = "linux")]
    if spans_monitors {
        use_fullscreen_on_all_monitors(window)?;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = context;

    window.show().map_err(|error| error.to_string())?;
    // Window managers move an ordinary window that is larger than its monitor.
    #[cfg(target_os = "linux")]
    window
        .set_fullscreen(spans_monitors)
        .map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())
}

pub fn hide_region_selector(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(REGION_SELECTOR_WINDOW_LABEL) {
        window.hide().map_err(|error| error.to_string())?;
    }

    Ok(())
}

pub fn ensure_target_preview_window(app: &AppHandle) -> Result<(), String> {
    if app
        .get_webview_window(TARGET_PREVIEW_WINDOW_LABEL)
        .is_some()
    {
        return Ok(());
    }

    let mut builder = WebviewWindowBuilder::new(
        app,
        TARGET_PREVIEW_WINDOW_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title("Record Screen Target Preview")
    .initialization_script(&surface_initialization_script("target-preview"))
    .inner_size(320.0, 180.0)
    .visible(false)
    .focused(false)
    .resizable(false)
    .always_on_top(true)
    .decorations(false)
    .skip_taskbar(true)
    .shadow(false)
    .transparent(true);

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder
            .icon(icon)
            .map_err(|error: TauriError| error.to_string())?;
    }

    let window = builder
        .build()
        .map_err(|error: TauriError| error.to_string())?;
    // GTK has no native window before the first show, and tao panics when asked to change
    // its input shape. `show_target_preview` sets this again once the window is visible.
    if !cfg!(target_os = "linux") {
        let _ = window.set_ignore_cursor_events(true);
    }
    Ok(())
}

pub fn show_target_preview(
    app: &AppHandle,
    preview: crate::target_preview::PreviewPresentation,
) -> Result<(), String> {
    ensure_target_preview_window(app)?;

    let sequence = TARGET_PREVIEW_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(window) = app.get_webview_window(TARGET_PREVIEW_WINDOW_LABEL) {
        let payload = serde_json::json!({
            "title": preview.title,
            "detail": preview.detail,
            "sequence": sequence,
            "style": match preview.style {
                crate::target_preview::PreviewStyle::Badge => "badge",
                crate::target_preview::PreviewStyle::RegionOutline => "region-outline",
            },
        });
        #[cfg(target_os = "macos")]
        {
            window
                .set_position(Position::Logical(tauri::LogicalPosition::new(
                    f64::from(preview.bounds.x),
                    f64::from(preview.bounds.y),
                )))
                .map_err(|error| error.to_string())?;
            window
                .set_size(Size::Logical(tauri::LogicalSize::new(
                    f64::from(preview.bounds.width.max(64)),
                    f64::from(preview.bounds.height.max(64)),
                )))
                .map_err(|error| error.to_string())?;
        }
        #[cfg(not(target_os = "macos"))]
        {
            window
                .set_position(Position::Physical(PhysicalPosition::new(
                    preview.bounds.x,
                    preview.bounds.y,
                )))
                .map_err(|error| error.to_string())?;
            window
                .set_size(Size::Physical(PhysicalSize::new(
                    preview.bounds.width.max(64),
                    preview.bounds.height.max(64),
                )))
                .map_err(|error| error.to_string())?;
        }
        let script = format!(
            "window.__RECORD_SCREEN_TARGET_PREVIEW_CONTEXT__ = {payload}; window.dispatchEvent(new Event('record-screen:target-preview'));"
        );
        let _ = window.eval(&script);
        window.show().map_err(|error| error.to_string())?;
        let _ = window.set_ignore_cursor_events(true);
        #[cfg(target_os = "macos")]
        {
            if preview.style == crate::target_preview::PreviewStyle::Badge {
                let _ = window.set_focus();
            } else {
                let _ = focus_launcher(app);
            }
        }
    }

    if preview.style == crate::target_preview::PreviewStyle::Badge {
        let app_handle = app.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(3000));
            if TARGET_PREVIEW_SEQUENCE.load(Ordering::Relaxed) != sequence {
                return;
            }

            let _ = hide_target_preview(&app_handle);
        });
    }

    Ok(())
}

pub fn hide_target_preview(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(TARGET_PREVIEW_WINDOW_LABEL) {
        if window.is_visible().unwrap_or(false) {
            window.hide().map_err(|error| error.to_string())?;
        }
    }

    Ok(())
}

pub fn show_custom_region_preview(app: &AppHandle) -> Result<(), String> {
    // The hidden launcher asks for it too, for example right after login.
    let is_launcher_visible = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .is_some_and(|launcher| launcher.is_visible().unwrap_or(false));
    if !is_launcher_visible {
        return Ok(());
    }

    let preview = crate::target_preview::preview_bounds_for_target_with_title(
        app,
        capture::CUSTOM_REGION_TARGET_ID,
        "Custom region".to_string(),
        crate::target_preview::PreviewStyle::RegionOutline,
    )?;

    if let Some(preview) = preview {
        show_target_preview(app, preview)?;
    } else {
        hide_target_preview(app)?;
    }

    Ok(())
}

/// Shows the recording controls, and creates them in the background if needed, for the same reason
/// as [`focus_launcher`].
pub fn show_hud(app: &AppHandle) -> Result<(), String> {
    IS_HUD_WANTED.store(true, Ordering::SeqCst);
    if app.get_webview_window(HUD_WINDOW_LABEL).is_some() {
        return present_hud(app);
    }
    let app = app.clone();
    thread::spawn(move || {
        let _creating = CREATING_WINDOW
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let result = ensure_hud_window(&app).and_then(|()| {
            // The recording may have ended in the meantime.
            if IS_HUD_WANTED.load(Ordering::SeqCst) {
                present_hud(&app)
            } else {
                Ok(())
            }
        });
        if let Err(error) = result {
            runtime_log::log_runtime_error(&format!("unable to show the HUD: {error}"));
        }
    });
    Ok(())
}

fn present_hud(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(HUD_WINDOW_LABEL) {
        let should_reposition = !window.is_visible().unwrap_or(false);
        runtime_log::log_runtime_info(&format!(
            "hud show requested | repositioned={should_reposition}"
        ));
        if window.is_minimized().map_err(|error| error.to_string())? {
            window.unminimize().map_err(|error| error.to_string())?;
        }
        window
            .set_size_constraints(hud_size_constraints())
            .map_err(|error| error.to_string())?;
        #[cfg(target_os = "macos")]
        window
            .set_size(Size::Logical(tauri::LogicalSize::new(
                f64::from(HUD_DEFAULT_WIDTH),
                f64::from(HUD_DEFAULT_HEIGHT),
            )))
            .map_err(|error| error.to_string())?;
        #[cfg(not(target_os = "macos"))]
        window
            .set_size(Size::Physical(PhysicalSize::new(
                HUD_DEFAULT_WIDTH,
                HUD_DEFAULT_HEIGHT,
            )))
            .map_err(|error| error.to_string())?;
        if should_reposition {
            position_hud_window(app, &window)?;
        }
        window
            .set_always_on_top(true)
            .map_err(|error| error.to_string())?;
        window.show().map_err(|error| error.to_string())?;
        #[cfg(target_os = "linux")]
        force_linux_hud_window_size(&window)?;
        runtime_log::log_runtime_info(&format!("hud shown | repositioned={should_reposition}"));
    }

    if let Ok(snapshot) = with_core(app, |core| core.snapshot()) {
        emit_recorder_state(app, &snapshot);
    }
    let _ = app.emit("recorder://hud-shown", ());

    Ok(())
}

pub fn hide_hud(app: &AppHandle) -> Result<(), String> {
    IS_HUD_WANTED.store(false, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window(HUD_WINDOW_LABEL) {
        if window.is_visible().unwrap_or(false) {
            window.hide().map_err(|error| error.to_string())?;
            runtime_log::log_runtime_info("hud hidden");
        }
    }

    Ok(())
}

pub fn start_hud_drag(app: &AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(HUD_WINDOW_LABEL)
        .ok_or_else(|| "HUD window is not available.".to_string())?;

    window.start_dragging().map_err(|error| error.to_string())
}

pub fn sync_hud_visibility(
    app: &AppHandle,
    snapshot: &RecorderSnapshot,
    show_hud_during_recording: bool,
) -> Result<(), String> {
    match snapshot.status {
        RecorderStatus::Idle => hide_hud(app),
        RecorderStatus::Recording | RecorderStatus::Paused | RecorderStatus::Finalizing => {
            if show_hud_during_recording {
                if app
                    .get_webview_window(HUD_WINDOW_LABEL)
                    .is_some_and(|window| window.is_visible().unwrap_or(false))
                {
                    return Ok(());
                }
                show_hud(app)
            } else {
                hide_hud(app)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::region_display_target_id;

    #[test]
    fn a_region_is_never_anchored_to_a_window() {
        assert_eq!(region_display_target_id("window:0x3a00004"), "full-desktop");
        assert_eq!(region_display_target_id("monitor:DP-1"), "monitor:DP-1");
        assert_eq!(region_display_target_id("full-desktop"), "full-desktop");
    }
}
