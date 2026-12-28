use storage::AppSettings;
use tauri::AppHandle;

use crate::{
    persist_settings,
    print_key::{self, PrintKeyStatus},
    with_core,
};

#[tauri::command]
pub fn complete_welcome(app: AppHandle) -> Result<AppSettings, String> {
    let settings = with_core(&app, |core| core.complete_welcome())?;
    persist_settings(&app)?;
    Ok(settings)
}

// Off the main thread: these run the desktop's settings tools.

#[tauri::command(async)]
pub fn get_print_key_status(app: AppHandle) -> Result<PrintKeyStatus, String> {
    print_key::status(&app)
}

#[tauri::command(async)]
pub fn take_print_key(app: AppHandle) -> Result<PrintKeyStatus, String> {
    print_key::take(&app)
}

#[tauri::command(async)]
pub fn give_back_print_key(app: AppHandle) -> Result<PrintKeyStatus, String> {
    print_key::give_back(&app)
}
