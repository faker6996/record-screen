use crate::{Frame, ScreenshotError, rgba_len};
use arboard::{Clipboard, ImageData};
use std::sync::Mutex;

static CLIPBOARD: Mutex<Option<Clipboard>> = Mutex::new(None);

pub(super) fn copy(frame: Frame) -> Result<(), ScreenshotError> {
    if rgba_len(frame.width, frame.height) != Some(frame.rgba.len()) {
        return Err(ScreenshotError::Clipboard("invalid RGBA dimensions".into()));
    }
    let image = ImageData {
        width: frame.width as usize,
        height: frame.height as usize,
        bytes: frame.rgba.as_slice().into(),
    };
    with_clipboard(|clipboard| clipboard.set_image(image.clone()))
        .map_err(ScreenshotError::Clipboard)
}

pub(super) fn copy_text(text: &str) -> Result<(), String> {
    with_clipboard(|clipboard| clipboard.set_text(text))
}

/// Tries a second time with a new connection. The connection stays open, because on Linux the
/// contents are gone once it closes.
fn with_clipboard(
    set: impl Fn(&mut Clipboard) -> Result<(), arboard::Error>,
) -> Result<(), String> {
    let mut slot = CLIPBOARD
        .lock()
        .map_err(|_| "clipboard lock poisoned".to_string())?;
    if slot.is_none() {
        *slot = Some(Clipboard::new().map_err(|error| error.to_string())?);
    }
    if let Some(clipboard) = slot.as_mut()
        && set(clipboard).is_ok()
    {
        return Ok(());
    }
    *slot = None;
    let mut clipboard = Clipboard::new().map_err(|error| error.to_string())?;
    set(&mut clipboard).map_err(|error| error.to_string())?;
    *slot = Some(clipboard);
    Ok(())
}
