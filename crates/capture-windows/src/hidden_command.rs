//! Helper programs that run without a console window of their own.

use std::{os::windows::process::CommandExt, process::Command};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The app has no console, so Windows would open one on screen for every console program it runs.
pub fn hidden_command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// PowerShell answers in the system's legacy code page by default, which garbles names such as
/// `Ảnh màn hình`.
pub fn powershell(script: &str) -> Command {
    let mut command = hidden_command("powershell");
    command.args([
        "-NoProfile",
        "-Command",
        &format!("[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; {script}"),
    ]);
    command
}
