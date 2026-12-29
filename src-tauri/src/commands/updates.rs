#[cfg(not(target_os = "windows"))]
use std::process::Command;

const RELEASE_PAGE: &str = "https://github.com/faker6996/record-screen/releases/latest";

/// Opens the download page in the browser. The address is fixed, so the web page cannot make the
/// app open anything else.
#[tauri::command]
pub fn open_release_page() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut command = capture_windows::hidden_command("rundll32");
    #[cfg(target_os = "windows")]
    command.arg("url.dll,FileProtocolHandler");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "linux")]
    let mut command = Command::new("xdg-open");

    let status = command
        .arg(RELEASE_PAGE)
        .status()
        .map_err(|error| format!("Unable to open the download page: {error}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("Unable to open {RELEASE_PAGE}"))
}
