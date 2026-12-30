use storage::expand_home_path;
use tauri::AppHandle;

use crate::clip_jobs::{self, ClipDetails, ClipFormat, SavedClip};

#[tauri::command]
pub async fn get_clip_details(recording_path: String) -> Result<Option<ClipDetails>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        clip_jobs::details(&expand_home_path(&recording_path))
    })
    .await
    .map_err(|error| format!("clip details task failed: {error}"))
}

#[tauri::command]
pub async fn trim_recording(
    app: AppHandle,
    recording_path: String,
    start_ms: u64,
    end_ms: u64,
) -> Result<Option<SavedClip>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        clip_jobs::trim(&app, &expand_home_path(&recording_path), start_ms, end_ms)
    })
    .await
    .map_err(|error| format!("trim task failed: {error}"))?
}

#[tauri::command]
pub async fn export_recording(
    app: AppHandle,
    recording_path: String,
    start_ms: u64,
    end_ms: u64,
    format: ClipFormat,
) -> Result<Option<SavedClip>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        clip_jobs::export(
            &app,
            &expand_home_path(&recording_path),
            start_ms,
            end_ms,
            format,
        )
    })
    .await
    .map_err(|error| format!("export task failed: {error}"))?
}

#[tauri::command]
pub fn cancel_clip_job(app: AppHandle) {
    clip_jobs::cancel(&app);
}
