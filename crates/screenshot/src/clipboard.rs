use crate::{Frame, ScreenshotError, rgba_len};
use arboard::{Clipboard, ImageData};
use std::sync::Mutex;

static CLIPBOARD: Mutex<Option<Clipboard>> = Mutex::new(None);

pub(super) fn copy(frame: Frame) -> Result<(), ScreenshotError> {
    let error = |e: arboard::Error| ScreenshotError::Clipboard(e.to_string());
    if rgba_len(frame.width, frame.height) != Some(frame.rgba.len()) {
        return Err(ScreenshotError::Clipboard("invalid RGBA dimensions".into()));
    }
    let image = ImageData {
        width: frame.width as usize,
        height: frame.height as usize,
        bytes: frame.rgba.as_slice().into(),
    };
    let mut slot = CLIPBOARD
        .lock()
        .map_err(|_| ScreenshotError::Clipboard("clipboard lock poisoned".into()))?;
    if slot.is_none() {
        *slot = Some(Clipboard::new().map_err(error)?);
    }
    if let Some(clipboard) = slot.as_mut()
        && clipboard.set_image(image.clone()).is_ok()
    {
        return Ok(());
    }
    *slot = None;
    let mut clipboard = Clipboard::new().map_err(error)?;
    clipboard.set_image(image).map_err(error)?;
    *slot = Some(clipboard);
    Ok(())
}
