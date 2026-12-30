use storage::expand_home_path;
use tauri::AppHandle;

use crate::bug_report::{self, Draft, Form};

#[tauri::command]
pub fn get_bug_report(app: AppHandle, recording_path: String) -> Form {
    bug_report::form_for(&app, &expand_home_path(&recording_path))
}

#[tauri::command]
pub fn save_bug_report_draft(app: AppHandle, recording_path: String, draft: Draft) {
    bug_report::save_draft(&app, expand_home_path(&recording_path), draft);
}

#[tauri::command]
pub async fn copy_bug_report(recording_path: String, draft: Draft) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        bug_report::copy(&expand_home_path(&recording_path), draft)
    })
    .await
    .map_err(|error| format!("copy bug report task failed: {error}"))?
}
