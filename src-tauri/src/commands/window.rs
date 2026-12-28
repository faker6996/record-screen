use tauri::{AppHandle, Manager, WebviewWindow};

#[tauri::command]
pub fn focus_launcher(app: AppHandle) -> Result<(), String> {
    crate::window::focus_launcher(&app)
}

#[tauri::command]
pub fn take_missed_error(window: WebviewWindow) -> Option<String> {
    // The HUD listens for errors too, but is only there during a recording.
    (window.label() == crate::window::MAIN_WINDOW_LABEL)
        .then(|| crate::take_missed_error(window.app_handle()))
        .flatten()
}

#[tauri::command]
pub fn show_hud(app: AppHandle) -> Result<(), String> {
    crate::window::show_hud(&app)
}

#[tauri::command]
pub fn hide_hud(app: AppHandle) -> Result<(), String> {
    crate::window::hide_hud(&app)
}

#[tauri::command]
pub fn show_region_selector(app: AppHandle) -> Result<(), String> {
    crate::window::show_region_selector(&app)
}

#[tauri::command]
pub fn hide_region_selector(app: AppHandle) -> Result<(), String> {
    crate::window::hide_region_selector(&app)
}

#[tauri::command]
pub fn show_custom_region_preview(app: AppHandle) -> Result<(), String> {
    crate::window::show_custom_region_preview(&app)
}

#[tauri::command]
pub fn hide_target_preview(app: AppHandle) -> Result<(), String> {
    crate::window::hide_target_preview(&app)
}

#[tauri::command]
pub fn start_hud_drag(app: AppHandle) -> Result<(), String> {
    crate::window::start_hud_drag(&app)
}
