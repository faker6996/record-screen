//! Still-image capture, PNG conversion and clipboard access for the screenshot feature.

use thiserror::Error;

/// A monitor's bounds in physical pixels on the virtual desktop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
}

/// Tightly packed, opaque RGBA8 pixels in physical resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Error)]
pub enum ScreenshotError {
    #[error("screenshots are not supported in this session: {0}")]
    Unsupported(String),
    #[error("the screenshot request was cancelled or denied")]
    Cancelled,
    /// The desktop asks for permission only while a window of the app has the focus, so this also
    /// happens when it was never asked.
    #[error(
        "The desktop does not allow Record Screen to take screenshots. Allow it in the system settings, under Apps."
    )]
    Denied,
    #[error("failed to capture the screen: {0}")]
    Capture(String),
    #[error("failed to process the PNG image: {0}")]
    Png(String),
    #[error("failed to copy the screenshot to the clipboard: {0}")]
    Clipboard(String),
}

mod clipboard;
#[cfg(target_os = "linux")]
mod linux_portal;
#[cfg(target_os = "linux")]
mod linux_x11;
#[cfg(any(test, target_os = "macos"))]
mod macos;
mod png_codec;
#[cfg(any(test, target_os = "windows"))]
mod windows;

fn rgba_len(width: u32, height: u32) -> Option<usize> {
    if width == 0 || height == 0 {
        return None;
    }
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)
}

fn capture_error(error: impl std::fmt::Display) -> ScreenshotError {
    ScreenshotError::Capture(error.to_string())
}

/// Captures one frame per monitor area, in the same order.
pub fn capture_monitors(areas: &[MonitorArea]) -> Result<Vec<Frame>, ScreenshotError> {
    if areas.is_empty() {
        return Ok(Vec::new());
    }
    for area in areas {
        rgba_len(area.width, area.height)
            .filter(|&size| size <= isize::MAX as usize)
            .ok_or_else(|| capture_error("invalid monitor dimensions"))?;
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
            linux_portal::capture(areas)
        } else {
            linux_x11::capture(areas)
        }
    }
    #[cfg(target_os = "windows")]
    {
        areas.iter().map(windows::capture).collect()
    }
    #[cfg(target_os = "macos")]
    {
        areas.iter().map(macos::capture).collect()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    Err(ScreenshotError::Unsupported(std::env::consts::OS.into()))
}

pub fn encode_png(frame: &Frame) -> Result<Vec<u8>, ScreenshotError> {
    png_codec::encode(frame)
}

pub fn decode_png(bytes: &[u8]) -> Result<Frame, ScreenshotError> {
    png_codec::decode(bytes)
}

/// Places the image on the system clipboard, where it stays available while the app runs.
pub fn copy_to_clipboard(frame: Frame) -> Result<(), ScreenshotError> {
    clipboard::copy(frame)
}

/// Like [`copy_to_clipboard`], for text.
pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    clipboard::copy_text(text)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn read_temporary_png(path: &std::path::Path) -> Result<Frame, ScreenshotError> {
    let data = std::fs::read(path);
    // A leftover file is not worth losing the capture over.
    let _ = std::fs::remove_file(path);
    decode_png(&data.map_err(capture_error)?)
}
