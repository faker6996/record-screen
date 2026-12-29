use tauri::{
    AppHandle, WebviewWindow,
    ipc::{InvokeBody, Request, Response},
};

use crate::screenshot::{self, FrameRegion, RecordingChoices, SaveMode, Trigger};

const SAVE_MODE_HEADER: &str = "x-save-mode";

fn png_body(request: &Request<'_>) -> Result<Vec<u8>, String> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(bytes.clone()),
        // Webviews without the custom IPC protocol deliver binary bodies as a JSON array.
        InvokeBody::Json(value) => serde_json::from_value(value.clone())
            .map_err(|_| "The screenshot image was not sent as binary data.".to_string()),
    }
}

async fn run_blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| format!("screenshot task failed: {error}"))?
}

#[tauri::command]
pub fn start_screenshot(app: AppHandle) {
    screenshot::start(&app, Trigger::Launcher);
}

#[tauri::command]
pub async fn get_screenshot_frame(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Response, String> {
    run_blocking(move || screenshot::frame_for(&app, window.label()).map(Response::new)).await
}

#[tauri::command]
pub async fn show_screenshot_overlay(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    run_blocking(move || screenshot::show_overlay(&app, &window)).await
}

#[tauri::command]
pub async fn copy_screenshot(
    app: AppHandle,
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<(), String> {
    let png = png_body(&request)?;
    run_blocking(move || screenshot::copy(&app, window.label(), &png)).await
}

#[tauri::command]
pub async fn save_screenshot(
    app: AppHandle,
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<Option<String>, String> {
    let mode = match request
        .headers()
        .get(SAVE_MODE_HEADER)
        .and_then(|value| value.to_str().ok())
    {
        Some("quick") => SaveMode::Quick,
        Some("dialog") => SaveMode::Dialog,
        _ => return Err("The screenshot save mode is missing or unknown.".to_string()),
    };
    let png = png_body(&request)?;
    run_blocking(move || screenshot::save(&app, window.label(), &png, mode)).await
}

/// `None` when a region cannot be recorded now, for example during a recording.
#[tauri::command]
pub async fn get_screenshot_recording_choices(
    app: AppHandle,
) -> Result<Option<RecordingChoices>, String> {
    run_blocking(move || screenshot::recording_choices(&app)).await
}

#[tauri::command]
pub async fn record_screenshot_region(
    app: AppHandle,
    window: WebviewWindow,
    region: FrameRegion,
) -> Result<(), String> {
    run_blocking(move || screenshot::record(&app, window.label(), region)).await
}

#[tauri::command]
pub async fn cancel_screenshot(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    run_blocking(move || screenshot::cancel(&app, window.label())).await
}
