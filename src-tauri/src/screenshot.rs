//! Screenshot sessions: freeze the desktop, show an annotation overlay on it, then copy or save the
//! image the overlay exports, or record the selected region instead. One overlay covers all monitors where that is possible, see
//! [`desktop_span`]; otherwise every monitor gets its own.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use app_core::RecorderStatus;
use screenshot::{Frame, MonitorArea, ScreenshotError};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::{
    capture_capabilities,
    commands::library,
    desktop_span::{self, DesktopSpan},
    emit_runtime_error,
    recording::{self, RecordingRegion},
    runtime_log,
    window::{self, surface_initialization_script},
    with_core,
};

pub(crate) const CLI_FLAG: &str = "--screenshot";
const WINDOW_LABEL_PREFIX: &str = "screenshot-";
/// Time for the window manager to repaint what was behind the launcher.
const LAUNCHER_HIDE_DELAY: Duration = Duration::from_millis(250);
const LAUNCHER_FOCUS_TIMEOUT: Duration = Duration::from_secs(3);
const SESSION_CLOSED: &str = "This screenshot session is no longer open.";
const FRAME_HEADER_LEN: usize = 8;
/// Smaller regions cannot be encoded on every platform. The page knows the same limit.
const MIN_RECORDING_SIDE: u32 = 64;
const RECORD_REQUESTED_EVENT: &str = "screenshot://record-requested";
/// An overlay that never draws would leave an invisible session blocking the shortcut.
const OVERLAY_READY_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trigger {
    /// The launcher hides itself first so it does not cover what the user wants to capture.
    Launcher,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveMode {
    Quick,
    Dialog,
}

/// A part of the frozen frame, in its pixels.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct FrameRegion {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// The sound a recording started from the overlay will have.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecordingChoices {
    mic_enabled: bool,
    system_audio_enabled: bool,
    supports_system_audio: bool,
}

#[derive(Default)]
pub(crate) struct ScreenshotState {
    session: Mutex<Option<Session>>,
    /// Signalled when the frames arrive and when the session ends.
    changed: Condvar,
    next_id: AtomicU64,
}

struct Session {
    id: u64,
    /// One entry per overlay; `None` until its monitor has been captured.
    frames: HashMap<String, Option<Arc<Frame>>>,
    /// The part of the desktop below each overlay.
    areas: HashMap<String, MonitorArea>,
    focus_label: Option<String>,
    spans_monitors: bool,
    has_visible_overlay: bool,
    restore_launcher: bool,
}

impl ScreenshotState {
    fn lock(&self) -> MutexGuard<'_, Option<Session>> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns `None` when a session is already open.
    fn begin(&self, restore_launcher: bool) -> Option<u64> {
        let mut session = self.lock();
        if session.is_some() {
            return None;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        *session = Some(Session {
            id,
            frames: HashMap::new(),
            areas: HashMap::new(),
            focus_label: None,
            spans_monitors: false,
            has_visible_overlay: false,
            restore_launcher,
        });
        Some(id)
    }

    fn take(&self, id: u64) -> Option<Session> {
        let mut session = self.lock();
        if session.as_ref().is_some_and(|current| current.id == id) {
            self.changed.notify_all();
            session.take()
        } else {
            None
        }
    }

    /// Runs `update` on the session `id`, or reports that it was closed in the meantime.
    fn update(&self, id: u64, update: impl FnOnce(&mut Session)) -> Result<(), ScreenshotError> {
        let mut session = self.lock();
        let session = session
            .as_mut()
            .filter(|session| session.id == id)
            .ok_or(ScreenshotError::Cancelled)?;
        update(session);
        self.changed.notify_all();
        Ok(())
    }

    /// Waits for the frame of `label`: overlays load while the screen is still being captured.
    fn wait_for_frame(&self, label: &str) -> Result<Arc<Frame>, String> {
        let session = self
            .changed
            .wait_while(self.lock(), |session| {
                session
                    .as_ref()
                    .and_then(|session| session.frames.get(label))
                    .is_some_and(Option::is_none)
            })
            .unwrap_or_else(PoisonError::into_inner);
        session
            .as_ref()
            .and_then(|session| session.frames.get(label).cloned().flatten())
            .ok_or_else(|| SESSION_CLOSED.to_string())
    }

    fn session_of(&self, label: &str) -> Result<u64, String> {
        self.lock()
            .as_ref()
            .filter(|session| session.frames.contains_key(label))
            .map(|session| session.id)
            .ok_or_else(|| SESSION_CLOSED.to_string())
    }
}

fn state(app: &AppHandle) -> tauri::State<'_, ScreenshotState> {
    app.state::<ScreenshotState>()
}

pub(crate) fn is_overlay_label(label: &str) -> bool {
    label.starts_with(WINDOW_LABEL_PREFIX)
}

pub(crate) fn is_active(app: &AppHandle) -> bool {
    state(app).lock().is_some()
}

/// Starts a session in the background. Does nothing but refocus when one is already open.
pub(crate) fn start(app: &AppHandle, trigger: Trigger) {
    let app = app.clone();
    thread::spawn(move || {
        let mut result = run(&app, trigger);
        if matches!(result, Err(ScreenshotError::Denied)) {
            result = request_access(&app).and_then(|()| run(&app, trigger));
        }
        match result {
            Ok(()) => {}
            Err(ScreenshotError::Cancelled) => {
                runtime_log::log_runtime_info("screenshot cancelled before the overlay opened");
            }
            Err(error) => {
                emit_runtime_error(&app, &error.to_string());
                let _ = window::focus_launcher(&app);
            }
        }
    });
}

fn run(app: &AppHandle, trigger: Trigger) -> Result<(), ScreenshotError> {
    let launcher_visible = trigger == Trigger::Launcher && is_launcher_visible(app);
    let Some(id) = state(app).begin(launcher_visible) else {
        focus_overlay(app);
        return Ok(());
    };
    if launcher_visible {
        let _ = window::hide_target_preview(app);
        hide_launcher(app);
    }
    match open_overlays(app, id) {
        Ok(()) => close_if_never_ready(app, id),
        Err(error) => {
            close(app, id);
            return Err(error);
        }
    }
    Ok(())
}

/// Makes the desktop ask whether the app may take screenshots, unless it has been answered.
///
/// Only Wayland desktops ask, and GNOME refuses to while another app has the focus. The picture
/// taken here shows the launcher, so it is thrown away.
pub(crate) fn request_access(app: &AppHandle) -> Result<(), ScreenshotError> {
    // Holding a session keeps the shortcut from asking a second time.
    let id = state(app).begin(false).ok_or(ScreenshotError::Cancelled)?;
    let was_visible = is_launcher_visible(app);
    let _ = window::open_launcher(app);
    wait_for_launcher_focus(app);
    let result = desktop_span::monitor_areas(app)
        .map_err(|error| ScreenshotError::Capture(error.to_string()))
        .and_then(|areas| screenshot::capture_monitors(&areas));
    if result.is_ok() && !was_visible {
        hide_launcher(app);
    }
    close(app, id);
    result.map(|_| ())
}

fn is_launcher_visible(app: &AppHandle) -> bool {
    app.get_webview_window(window::MAIN_WINDOW_LABEL)
        .is_some_and(|launcher| launcher.is_visible().unwrap_or(false))
}

fn hide_launcher(app: &AppHandle) {
    if let Some(launcher) = app.get_webview_window(window::MAIN_WINDOW_LABEL) {
        let _ = launcher.hide();
    }
    thread::sleep(LAUNCHER_HIDE_DELAY);
}

fn wait_for_launcher_focus(app: &AppHandle) {
    let started_at = Instant::now();
    while started_at.elapsed() < LAUNCHER_FOCUS_TIMEOUT {
        let is_focused = app
            .get_webview_window(window::MAIN_WINDOW_LABEL)
            .is_some_and(|launcher| launcher.is_focused().unwrap_or(false));
        if is_focused {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn open_overlays(app: &AppHandle, id: u64) -> Result<(), ScreenshotError> {
    let started_at = Instant::now();
    let capture_error = |error: tauri::Error| ScreenshotError::Capture(error.to_string());
    let monitors = desktop_span::monitor_areas(app).map_err(capture_error)?;
    let span = desktop_span::of(&monitors);
    let areas = match &span {
        Some(span) => vec![span.bounds],
        None => monitors,
    };
    if areas.is_empty() {
        return Err(ScreenshotError::Capture("no monitor is available".into()));
    }
    let cursor = app.cursor_position().unwrap_or_default();
    let focus_index = desktop_span::area_index_at(&areas, cursor.x, cursor.y).unwrap_or(0);
    let script = overlay_script(span.as_ref(), cursor.x, cursor.y);

    let labels: Vec<String> = (0..areas.len())
        .map(|index| format!("{WINDOW_LABEL_PREFIX}{id}-{index}"))
        .collect();
    state(app).update(id, |session| {
        session.focus_label = labels.get(focus_index).cloned();
        session.spans_monitors = span.is_some();
        session.frames = labels.iter().map(|label| (label.clone(), None)).collect();
        session.areas = labels.iter().cloned().zip(areas.iter().copied()).collect();
    })?;

    // A webview takes longer to start than the screen takes to capture, so do both at once. The
    // windows stay hidden until they have drawn their frame and cannot end up in the picture.
    let (frames, captured_ms, built) = thread::scope(|scope| {
        let capture = scope.spawn(|| {
            let frames = screenshot::capture_monitors(&areas);
            (frames, started_at.elapsed().as_millis())
        });
        let built = labels
            .iter()
            .zip(&areas)
            .try_for_each(|(label, area)| build_overlay(app, label, area, &script));
        let (frames, captured_ms) = capture.join().unwrap_or_else(|_| {
            let error = ScreenshotError::Capture("the capture thread panicked".into());
            (Err(error), 0)
        });
        (frames, captured_ms, built)
    });
    let frames = frames?;
    built.map_err(capture_error)?;

    state(app).update(id, |session| {
        for (label, frame) in labels.iter().zip(frames) {
            session.frames.insert(label.clone(), Some(Arc::new(frame)));
        }
    })?;
    runtime_log::log_runtime_info(&format!(
        "screenshot overlays created | windows={} | capture_ms={captured_ms} | total_ms={}",
        areas.len(),
        started_at.elapsed().as_millis(),
    ));
    Ok(())
}

fn overlay_script(span: Option<&DesktopSpan>, cursor_x: f64, cursor_y: f64) -> String {
    let mut script = surface_initialization_script("screenshot");
    if let Some(span) = span {
        // Lets the page keep its toolbar on one monitor instead of across the bezel.
        let displays = span.displays_from(cursor_x, cursor_y);
        script.push_str(&format!(" window.__RECORD_SCREEN_DISPLAYS__ = {displays};"));
    }
    script
}

fn build_overlay(
    app: &AppHandle,
    label: &str,
    area: &MonitorArea,
    script: &str,
) -> tauri::Result<()> {
    let scale = area.scale_factor.max(1.0);
    // Built hidden: the page calls `show_screenshot_overlay` once the frozen frame is drawn, so
    // the user never sees an empty window.
    let overlay = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("Record Screen Screenshot")
        .initialization_script(script)
        .inner_size(
            f64::from(area.width) / scale,
            f64::from(area.height) / scale,
        )
        .position(f64::from(area.x) / scale, f64::from(area.y) / scale)
        .visible(false)
        .always_on_top(true)
        .decorations(false)
        .skip_taskbar(true)
        .shadow(false)
        .build()?;

    // Logical coordinates are ambiguous between monitors with different scale factors.
    #[cfg(not(target_os = "macos"))]
    {
        overlay.set_position(PhysicalPosition::new(area.x, area.y))?;
        overlay.set_size(PhysicalSize::new(area.width, area.height))?;
    }
    Ok(())
}

fn close_if_never_ready(app: &AppHandle, id: u64) {
    thread::sleep(OVERLAY_READY_TIMEOUT);
    let is_stuck = state(app)
        .lock()
        .as_ref()
        .is_some_and(|session| session.id == id && !session.has_visible_overlay);
    if is_stuck {
        close(app, id);
        emit_runtime_error(app, "The screenshot editor did not open in time.");
    }
}

fn focus_overlay(app: &AppHandle) {
    let label = state(app)
        .lock()
        .as_ref()
        .filter(|session| session.has_visible_overlay)
        .and_then(|session| session.focus_label.clone());
    if let Some(overlay) = label.and_then(|label| app.get_webview_window(&label)) {
        let _ = overlay.set_focus();
    }
}

fn close(app: &AppHandle, id: u64) {
    let Some(session) = state(app).take(id) else {
        return;
    };
    for label in session.frames.keys() {
        if let Some(overlay) = app.get_webview_window(label) {
            let _ = overlay.destroy();
        }
    }
    if session.restore_launcher {
        if let Some(launcher) = app.get_webview_window(window::MAIN_WINDOW_LABEL) {
            let _ = launcher.show();
        }
    }
}

/// Closes the whole session when the overlay `label` goes away, for example through Alt+F4.
pub(crate) fn close_for_window(app: &AppHandle, label: &str) {
    if let Ok(id) = state(app).session_of(label) {
        // Destroying windows from inside a window event handler can re-enter the event loop.
        let app = app.clone();
        thread::spawn(move || close(&app, id));
    }
}

/// The frozen frame of an overlay: width and height as little-endian `u32`, then RGBA pixels.
///
/// Raw pixels on purpose: encoding the screen as PNG only to decode it again in the page delays
/// the overlay.
pub(crate) fn frame_for(app: &AppHandle, label: &str) -> Result<Vec<u8>, String> {
    let frame = state(app).wait_for_frame(label)?;
    let mut message = Vec::with_capacity(FRAME_HEADER_LEN + frame.rgba.len());
    message.extend_from_slice(&frame.width.to_le_bytes());
    message.extend_from_slice(&frame.height.to_le_bytes());
    message.extend_from_slice(&frame.rgba);
    Ok(message)
}

pub(crate) fn show_overlay(app: &AppHandle, overlay: &WebviewWindow) -> Result<(), String> {
    let (should_focus, spans_monitors) = {
        let state = state(app);
        let mut session = state.lock();
        let session = session
            .as_mut()
            .filter(|session| session.frames.contains_key(overlay.label()))
            .ok_or_else(|| SESSION_CLOSED.to_string())?;
        session.has_visible_overlay = true;
        (
            session.focus_label.as_deref() == Some(overlay.label()),
            session.spans_monitors,
        )
    };
    present(overlay, should_focus, spans_monitors)
}

fn present(
    overlay: &WebviewWindow,
    should_focus: bool,
    spans_monitors: bool,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if spans_monitors {
        window::use_fullscreen_on_all_monitors(overlay)?;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = spans_monitors;
    overlay.show().map_err(|error| error.to_string())?;
    // Fullscreen keeps panels and docks from covering the frozen frame. macOS would move the
    // window to its own space with an animation, so it relies on always-on-top instead.
    #[cfg(not(target_os = "macos"))]
    overlay
        .set_fullscreen(true)
        .map_err(|error| error.to_string())?;
    if should_focus {
        overlay.set_focus().map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(crate) fn copy(app: &AppHandle, label: &str, png: &[u8]) -> Result<(), String> {
    let id = state(app).session_of(label)?;
    let frame = screenshot::decode_png(png).map_err(|error| error.to_string())?;
    let (width, height) = (frame.width, frame.height);
    screenshot::copy_to_clipboard(frame).map_err(|error| error.to_string())?;
    runtime_log::log_runtime_info(&format!("screenshot copied | size={width}x{height}"));
    close(app, id);
    Ok(())
}

pub(crate) fn save(
    app: &AppHandle,
    label: &str,
    png: &[u8],
    mode: SaveMode,
) -> Result<Option<String>, String> {
    let id = state(app).session_of(label)?;
    // Never write bytes the page sent without checking that they are an image.
    screenshot::decode_png(png).map_err(|error| error.to_string())?;
    let directory = with_core(app, |core| core.settings().screenshot_directory)?;

    let path = match mode {
        SaveMode::Quick => {
            storage::write_new_screenshot(&directory, png).map_err(|error| error.to_string())?
        }
        SaveMode::Dialog => {
            // The dialog belongs to another process and would open underneath the overlays.
            set_overlays_visible(app, id, false);
            let result = pick_destination(&directory).and_then(|destination| {
                let Some(path) = destination else {
                    return Ok(None);
                };
                std::fs::write(&path, png)
                    .map(|()| Some(path))
                    .map_err(|error| format!("failed to save the screenshot: {error}"))
            });
            match result {
                Ok(Some(path)) => path,
                other => {
                    set_overlays_visible(app, id, true);
                    return other.map(|_| None);
                }
            }
        }
    };

    runtime_log::log_runtime_info(&format!("screenshot saved | output={}", path.display()));
    close(app, id);
    Ok(Some(path.display().to_string()))
}

fn pick_destination(directory: &str) -> Result<Option<PathBuf>, String> {
    let suggested = storage::next_screenshot_path(directory).map_err(|error| error.to_string())?;
    let destination = library::pick_save_destination(&suggested, &library::SCREENSHOT_SAVE_DIALOG)?;
    Ok(destination.map(|path| match path.extension() {
        Some(_) => path,
        None => path.with_extension("png"),
    }))
}

fn set_overlays_visible(app: &AppHandle, id: u64, visible: bool) {
    let (labels, focus_label, spans_monitors) = match state(app).lock().as_ref() {
        Some(session) if session.id == id => (
            session.frames.keys().cloned().collect::<Vec<_>>(),
            session.focus_label.clone(),
            session.spans_monitors,
        ),
        _ => return,
    };
    for label in labels {
        if let Some(overlay) = app.get_webview_window(&label) {
            let result = if visible {
                present(
                    &overlay,
                    focus_label.as_ref() == Some(&label),
                    spans_monitors,
                )
            } else {
                overlay.hide().map_err(|error| error.to_string())
            };
            if let Err(error) = result {
                runtime_log::log_runtime_error(&format!(
                    "unable to change screenshot overlay visibility: {error}"
                ));
            }
        }
    }
}

/// Whether a region selected on an overlay can be recorded right now. XWayland does not show the
/// other windows, so a region recorded through it would stay black.
fn can_record(app: &AppHandle) -> bool {
    let is_wayland = cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty());
    let is_idle = with_core(app, |core| core.recorder_status())
        .is_ok_and(|status| status == RecorderStatus::Idle);
    is_idle && !is_wayland && capture_capabilities::supports_custom_region()
}

pub(crate) fn recording_choices(app: &AppHandle) -> Result<Option<RecordingChoices>, String> {
    if !can_record(app) {
        return Ok(None);
    }
    let settings = with_core(app, |core| core.settings())?;
    Ok(Some(RecordingChoices {
        mic_enabled: settings.mic_enabled,
        system_audio_enabled: settings.system_audio_enabled,
        supports_system_audio: capture_capabilities::current_capture_capabilities()
            .supports_system_audio,
    }))
}

/// Lets the recording shortcut record the selected region while an overlay is open, instead of a
/// video of the frozen screen. Returns `false` when there is no overlay to ask.
pub(crate) fn request_recording(app: &AppHandle) -> bool {
    let is_open = state(app)
        .lock()
        .as_ref()
        .is_some_and(|session| session.has_visible_overlay);
    is_open && can_record(app) && app.emit(RECORD_REQUESTED_EVENT, ()).is_ok()
}

/// Closes the session and records `region` of the overlay `label` live.
pub(crate) fn record(app: &AppHandle, label: &str, region: FrameRegion) -> Result<(), String> {
    let id = state(app).session_of(label)?;
    let frame = state(app).wait_for_frame(label)?;
    if !can_record(app) {
        return Err("A region cannot be recorded right now.".to_string());
    }
    let area = state(app)
        .lock()
        .as_ref()
        .and_then(|session| session.areas.get(label).copied())
        .ok_or_else(|| SESSION_CLOSED.to_string())?;
    let region = recording_region(
        region,
        (frame.width, frame.height),
        recording_source(&area)?,
    )?;

    // The launcher would end up in the video.
    let _ = state(app).update(id, |session| session.restore_launcher = false);
    close(app, id);
    thread::sleep(LAUNCHER_HIDE_DELAY);
    if let Err(error) = recording::start_region_recording(app, region) {
        emit_runtime_error(app, &error);
        let _ = window::focus_launcher(app);
    }
    Ok(())
}

/// What the recorder has to be told to find a monitor or the whole desktop again.
struct RecordingSource {
    capture_target_id: String,
    origin_x: i32,
    origin_y: i32,
    width: u32,
    height: u32,
    scale_factor_milli: u32,
}

#[cfg(not(target_os = "macos"))]
fn recording_source(area: &MonitorArea) -> Result<RecordingSource, String> {
    Ok(RecordingSource {
        capture_target_id: capture::FULL_DESKTOP_TARGET_ID.to_string(),
        origin_x: area.x,
        origin_y: area.y,
        width: area.width,
        height: area.height,
        scale_factor_milli: (area.scale_factor.max(1.0) * 1000.0).round() as u32,
    })
}

/// macOS records one display at a time and measures regions in the units of that display.
#[cfg(target_os = "macos")]
fn recording_source(area: &MonitorArea) -> Result<RecordingSource, String> {
    let scale = area.scale_factor.max(1.0);
    let left = (f64::from(area.x) / scale).round() as i32;
    let top = (f64::from(area.y) / scale).round() as i32;
    capture_macos::list_capture_targets()
        .into_iter()
        .find_map(|target| {
            let (origin_x, origin_y, width, height, scale_factor_milli) =
                capture_macos::logical_target_display_context(&target.id)?;
            let to_source = |length: u32| {
                (f64::from(length) * f64::from(scale_factor_milli) / 1000.0).round() as u32
            };
            ((origin_x, origin_y) == (left, top)).then(|| RecordingSource {
                capture_target_id: target.id,
                origin_x,
                origin_y,
                width: to_source(width),
                height: to_source(height),
                scale_factor_milli,
            })
        })
        .ok_or_else(|| "The display of this region was not found.".to_string())
}

fn recording_region(
    region: FrameRegion,
    (frame_width, frame_height): (u32, u32),
    source: RecordingSource,
) -> Result<RecordingRegion, String> {
    let is_inside = region
        .x
        .checked_add(region.width)
        .is_some_and(|right| right <= frame_width)
        && region
            .y
            .checked_add(region.height)
            .is_some_and(|bottom| bottom <= frame_height);
    if !is_inside || region.width < MIN_RECORDING_SIDE || region.height < MIN_RECORDING_SIDE {
        return Err(format!(
            "Select at least {MIN_RECORDING_SIDE} × {MIN_RECORDING_SIDE} pixels to record."
        ));
    }
    let across = |value: u32| scaled(value, source.width, frame_width);
    let down = |value: u32| scaled(value, source.height, frame_height);
    Ok(RecordingRegion {
        x: across(region.x),
        y: down(region.y),
        width: across(region.width),
        height: down(region.height),
        source_capture_target_id: source.capture_target_id,
        source_origin_x: source.origin_x,
        source_origin_y: source.origin_y,
        source_scale_factor_milli: source.scale_factor_milli,
    })
}

fn scaled(value: u32, to: u32, from: u32) -> u32 {
    (u64::from(value) * u64::from(to) / u64::from(from.max(1))) as u32
}

pub(crate) fn cancel(app: &AppHandle, label: &str) -> Result<(), String> {
    let id = state(app).session_of(label)?;
    close(app, id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{FrameRegion, RecordingSource, ScreenshotState, recording_region};
    use screenshot::Frame;

    #[test]
    fn only_one_session_opens_at_a_time() {
        let state = ScreenshotState::default();
        let first = state.begin(false).expect("first session opens");
        assert!(state.begin(false).is_none());

        assert!(state.take(first).is_some());
        let second = state
            .begin(true)
            .expect("a new session opens after closing");
        assert_ne!(first, second);
        assert!(state.take(first).is_none(), "a stale id must not close it");
        assert!(
            state
                .take(second)
                .is_some_and(|session| session.restore_launcher)
        );
    }

    fn region_on_a_monitor(
        region: (u32, u32, u32, u32),
        source_size: (u32, u32),
    ) -> Result<(u32, u32, u32, u32), String> {
        let (x, y, width, height) = region;
        let region = FrameRegion {
            x,
            y,
            width,
            height,
        };
        let source = RecordingSource {
            capture_target_id: "full-desktop".to_string(),
            origin_x: 1920,
            origin_y: 0,
            width: source_size.0,
            height: source_size.1,
            scale_factor_milli: 1000,
        };
        recording_region(region, (2880, 1800), source).map(|region| {
            assert_eq!((region.source_origin_x, region.source_origin_y), (1920, 0));
            (region.x, region.y, region.width, region.height)
        })
    }

    #[test]
    fn records_the_selected_part_of_the_monitor() {
        let selection = (300, 200, 640, 360);
        assert_eq!(region_on_a_monitor(selection, (2880, 1800)), Ok(selection));
        // The frame can have more pixels than the units the recorder measures the monitor in.
        assert_eq!(
            region_on_a_monitor(selection, (1440, 900)),
            Ok((150, 100, 320, 180))
        );
    }

    #[test]
    fn does_not_record_a_region_that_is_too_small_or_outside() {
        for region in [
            (0, 0, 63, 200),
            (0, 0, 200, 63),
            (2800, 0, 100, 100),
            (u32::MAX, 0, 100, 100),
        ] {
            assert!(region_on_a_monitor(region, (2880, 1800)).is_err());
        }
    }

    #[test]
    fn rejects_windows_outside_the_session() {
        let state = ScreenshotState::default();
        state.begin(false);
        assert!(state.session_of("main").is_err());
    }

    #[test]
    fn a_page_waits_until_its_frame_is_captured() {
        let state = ScreenshotState::default();
        let id = state.begin(false).expect("session opens");
        let label = "screenshot-0-0";
        state
            .update(id, |session| {
                session.frames.insert(label.to_string(), None);
            })
            .expect("session is open");

        std::thread::scope(|scope| {
            let page = scope.spawn(|| state.wait_for_frame(label));
            let frame = Frame {
                width: 1,
                height: 1,
                rgba: vec![1, 2, 3, 255],
            };
            state
                .update(id, |session| {
                    session
                        .frames
                        .insert(label.to_string(), Some(Arc::new(frame.clone())));
                })
                .expect("session is open");
            assert_eq!(*page.join().unwrap().expect("the frame arrives"), frame);
        });
    }

    #[test]
    fn closing_the_session_releases_a_waiting_page() {
        let state = ScreenshotState::default();
        let id = state.begin(false).expect("session opens");
        state
            .update(id, |session| {
                session.frames.insert("screenshot-0-0".to_string(), None);
            })
            .expect("session is open");

        std::thread::scope(|scope| {
            let page = scope.spawn(|| state.wait_for_frame("screenshot-0-0"));
            state.take(id);
            assert!(page.join().unwrap().is_err());
        });
        assert!(state.update(id, |_| {}).is_err());
    }
}
