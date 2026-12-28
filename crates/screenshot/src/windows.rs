fn bgra_to_rgba(bytes: &mut [u8]) {
    for p in bytes.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
}

#[cfg(target_os = "windows")]
pub(super) fn capture(area: &crate::MonitorArea) -> Result<crate::Frame, crate::ScreenshotError> {
    use crate::{Frame, capture_error, rgba_len};
    use ::windows::Win32::Graphics::Gdi::*;

    struct Screen(HDC);
    impl Drop for Screen {
        fn drop(&mut self) {
            unsafe {
                let _ = ReleaseDC(None, self.0);
            }
        }
    }
    struct Memory(HDC);
    impl Drop for Memory {
        fn drop(&mut self) {
            unsafe {
                let _ = DeleteDC(self.0);
            }
        }
    }
    struct Bitmap(HBITMAP);
    impl Drop for Bitmap {
        fn drop(&mut self) {
            unsafe {
                let _ = DeleteObject(self.0.into());
            }
        }
    }
    struct Selection(HDC, HGDIOBJ);
    impl Drop for Selection {
        fn drop(&mut self) {
            unsafe {
                let _ = SelectObject(self.0, self.1);
            }
        }
    }

    let (width, height) = (area.width, area.height);
    let w = i32::try_from(width).map_err(capture_error)?;
    let h = i32::try_from(height).map_err(capture_error)?;
    let len = rgba_len(width, height)
        .filter(|&n| n <= u32::MAX as usize)
        .ok_or_else(|| capture_error("invalid DIB size"))?;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let mut rgba = unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(capture_error("GetDC failed"));
        }
        let screen = Screen(screen);
        let bitmap = Bitmap(
            CreateDIBSection(Some(screen.0), &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .map_err(capture_error)?,
        );
        if bits.is_null() {
            return Err(capture_error("missing DIB pixels"));
        }
        let dc = CreateCompatibleDC(Some(screen.0));
        if dc.is_invalid() {
            return Err(capture_error("CreateCompatibleDC failed"));
        }
        let dc = Memory(dc);
        let old = SelectObject(dc.0, bitmap.0.into());
        if old.is_invalid() {
            return Err(capture_error("SelectObject failed"));
        }
        let _selection = Selection(dc.0, old);
        BitBlt(
            dc.0,
            0,
            0,
            w,
            h,
            Some(screen.0),
            area.x,
            area.y,
            SRCCOPY | CAPTUREBLT,
        )
        .map_err(capture_error)?;
        // Finish queued GDI writes before reading the top-down, DWORD-aligned DIB.
        GdiFlush().ok().map_err(capture_error)?;
        std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec()
    };
    bgra_to_rgba(&mut rgba);
    Ok(Frame {
        width,
        height,
        rgba,
    })
}

#[test]
fn opaque_rgba() {
    let mut bytes = [3, 2, 1, 0, 6, 5, 4, 8];
    bgra_to_rgba(&mut bytes);
    assert_eq!(bytes, [1, 2, 3, 255, 4, 5, 6, 255]);
}
