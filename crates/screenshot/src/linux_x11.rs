use crate::{Frame, MonitorArea, ScreenshotError, capture_error, rgba_len};
use x11rb::{
    connection::Connection,
    protocol::xproto::{ConnectionExt, ImageFormat, ImageOrder},
};

struct Layout {
    bytes: usize,
    pad: usize,
    little: bool,
    masks: [u32; 3],
}

impl Layout {
    fn stride(&self, width: usize) -> usize {
        (width * self.bytes).next_multiple_of(self.pad)
    }

    fn convert(&self, src: &[u8], dst: &mut [u8]) {
        for (p, out) in src.chunks_exact(self.bytes).zip(dst.chunks_exact_mut(4)) {
            let mut bytes = [0; 4];
            let value = if self.little {
                bytes[..self.bytes].copy_from_slice(p);
                u32::from_le_bytes(bytes)
            } else {
                bytes[4 - self.bytes..].copy_from_slice(p);
                u32::from_be_bytes(bytes)
            };
            for (channel, mask) in out.iter_mut().zip(self.masks) {
                let shift = mask.trailing_zeros();
                let max = u64::from(mask >> shift);
                *channel = ((u64::from((value & mask) >> shift) * 255 + max / 2) / max) as u8;
            }
            out[3] = 255;
        }
    }
}

#[derive(Debug, PartialEq)]
struct Clip {
    start: u16,
    count: u16,
    offset: usize,
}

fn clip(origin: i32, size: u32, limit: u16) -> Option<Clip> {
    let origin = i64::from(origin);
    let start = origin.max(0);
    let end = (origin + i64::from(size)).min(i64::from(limit));
    (end > start).then(|| Clip {
        start: start as u16,
        count: (end - start) as u16,
        offset: (start - origin) as usize,
    })
}

pub(super) fn capture(areas: &[MonitorArea]) -> Result<Vec<Frame>, ScreenshotError> {
    let (conn, index) = x11rb::connect(None).map_err(capture_error)?;
    let setup = conn.setup();
    let screen = setup
        .roots
        .get(index)
        .ok_or_else(|| capture_error("missing X11 screen"))?;
    let root = screen.root;
    let geometry = conn
        .get_geometry(root)
        .map_err(capture_error)?
        .reply()
        .map_err(capture_error)?;
    let format = setup
        .pixmap_formats
        .iter()
        .find(|f| f.depth == geometry.depth)
        .ok_or_else(|| capture_error("missing root pixmap format"))?;
    let visual = screen
        .allowed_depths
        .iter()
        .flat_map(|d| &d.visuals)
        .find(|v| v.visual_id == screen.root_visual)
        .ok_or_else(|| capture_error("missing root visual"))?;
    let masks = [visual.red_mask, visual.green_mask, visual.blue_mask];
    if !matches!(format.bits_per_pixel, 24 | 32)
        || !matches!(format.scanline_pad, 8 | 16 | 32)
        || masks.contains(&0)
    {
        return Err(ScreenshotError::Unsupported("X11 pixel format".into()));
    }
    let layout = Layout {
        bytes: usize::from(format.bits_per_pixel / 8),
        pad: usize::from(format.scanline_pad / 8),
        little: setup.image_byte_order == ImageOrder::LSB_FIRST,
        masks,
    };

    areas
        .iter()
        .map(|area| {
            let (width, height) = (area.width, area.height);
            let len = rgba_len(width, height).ok_or_else(|| capture_error("invalid frame size"))?;
            let mut rgba = Vec::new();
            rgba.try_reserve_exact(len).map_err(capture_error)?;
            rgba.resize(len, 0);
            let x = clip(area.x, width, geometry.width);
            let y = clip(area.y, height, geometry.height);
            if x.as_ref().is_none_or(|c| u32::from(c.count) != width)
                || y.as_ref().is_none_or(|c| u32::from(c.count) != height)
            {
                for alpha in rgba.iter_mut().skip(3).step_by(4) {
                    *alpha = 255;
                }
            }
            if let (Some(x), Some(y)) = (x, y) {
                let stride = layout.stride(x.count.into());
                let band_rows = (8 * 1024 * 1024 / stride).min(u16::MAX as usize) as u16;
                let mut row = 0;
                while row < y.count {
                    let rows = band_rows.min(y.count - row);
                    let reply = conn
                        .get_image(
                            ImageFormat::Z_PIXMAP,
                            root,
                            i16::try_from(x.start).map_err(capture_error)?,
                            i16::try_from(y.start + row).map_err(capture_error)?,
                            x.count,
                            rows,
                            u32::MAX,
                        )
                        .map_err(capture_error)?
                        .reply()
                        .map_err(capture_error)?;
                    let data = reply
                        .data
                        .get(..stride * usize::from(rows))
                        .ok_or_else(|| capture_error("short X11 image"))?;
                    for (i, src) in data.chunks_exact(stride).enumerate() {
                        let start =
                            ((y.offset + usize::from(row) + i) * width as usize + x.offset) * 4;
                        layout.convert(src, &mut rgba[start..start + usize::from(x.count) * 4]);
                    }
                    row += rows;
                }
            }
            Ok(Frame {
                width,
                height,
                rgba,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipping() {
        assert_eq!(
            clip(-3, 9, 4),
            Some(Clip {
                start: 0,
                count: 4,
                offset: 3
            })
        );
        assert_eq!(
            clip(3, 5, 4),
            Some(Clip {
                start: 3,
                count: 1,
                offset: 0
            })
        );
        assert_eq!(clip(-5, 5, 4), None);
        assert_eq!(clip(i32::MAX, u32::MAX, 4), None);
    }
    #[test]
    fn orders_and_padding() {
        for bytes in [3, 4] {
            for little in [true, false] {
                let layout = Layout {
                    bytes,
                    pad: 4,
                    little,
                    masks: [0xff0000, 0xff00, 0xff],
                };
                assert_eq!(layout.stride(1), 4);
                let src = match (little, bytes) {
                    (true, _) => [3, 2, 1, 99],
                    (false, 3) => [1, 2, 3, 99],
                    _ => [99, 1, 2, 3],
                };
                let mut out = [0; 4];
                layout.convert(&src, &mut out);
                assert_eq!(out, [1, 2, 3, 255]);
            }
        }
    }
}
