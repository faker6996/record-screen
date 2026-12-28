use crate::{Frame, ScreenshotError, rgba_len};
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Transformations};

fn error(e: impl std::fmt::Display) -> ScreenshotError {
    ScreenshotError::Png(e.to_string())
}

pub(super) fn encode(frame: &Frame) -> Result<Vec<u8>, ScreenshotError> {
    if rgba_len(frame.width, frame.height) != Some(frame.rgba.len()) {
        return Err(error("invalid RGBA dimensions"));
    }
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, frame.width, frame.height);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_color(ColorType::Rgba);
    encoder.set_compression(Compression::Fast);
    let mut writer = encoder.write_header().map_err(error)?;
    writer.write_image_data(&frame.rgba).map_err(error)?;
    writer.finish().map_err(error)?;
    Ok(bytes)
}

pub(super) fn decode(bytes: &[u8]) -> Result<Frame, ScreenshotError> {
    let mut decoder = Decoder::new(bytes);
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(Transformations::normalize_to_color8());
    let header = decoder.read_header_info().map_err(error)?;
    let (width, height) = (header.width, header.height);
    let len = rgba_len(width, height)
        .filter(|&n| width <= 32768 && height <= 32768 && n <= 256 * 1024 * 1024)
        .ok_or_else(|| error("invalid or oversized PNG dimensions"))?;
    let mut reader = decoder.read_info().map_err(error)?;
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(len).map_err(error)?;
    rgba.resize(len, 0);
    let info = reader.next_frame(&mut rgba).map_err(error)?;
    if info.width != width || info.height != height || info.bit_depth != BitDepth::Eight {
        return Err(error("unexpected PNG frame format"));
    }
    reader.finish().map_err(error)?;
    if info.color_type != ColorType::Rgba {
        // Expand backwards so the source and destination can share one allocation.
        for i in (0..len / 4).rev() {
            let p = i * info.color_type.samples();
            let pixel = match info.color_type {
                ColorType::Grayscale => [rgba[p], rgba[p], rgba[p], 255],
                ColorType::GrayscaleAlpha => [rgba[p], rgba[p], rgba[p], rgba[p + 1]],
                ColorType::Rgb => [rgba[p], rgba[p + 1], rgba[p + 2], 255],
                _ => return Err(error("unexpected PNG color type")),
            };
            rgba[i * 4..i * 4 + 4].copy_from_slice(&pixel);
        }
    }
    Ok(Frame {
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let frame = Frame {
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 4, 5, 6, 7, 255],
        };
        assert_eq!(decode(&encode(&frame).unwrap()).unwrap(), frame);
    }
    #[test]
    fn invalid() {
        for (width, height) in [(0, 1), (1, 0), (1, 2), (u32::MAX, u32::MAX)] {
            assert!(
                encode(&Frame {
                    width,
                    height,
                    rgba: vec![]
                })
                .is_err()
            );
        }
        assert!(decode(b"invalid").is_err());
    }
    #[test]
    fn limits() {
        for (w, h) in [(32769, 1), (1, 32769), (8192, 8193)] {
            let mut bytes = Vec::new();
            Encoder::new(&mut bytes, w, h).write_header().unwrap();
            assert!(
                decode(&bytes)
                    .unwrap_err()
                    .to_string()
                    .contains("oversized")
            );
        }
    }
    #[test]
    fn normalize() {
        for (color, depth, data, expected) in [
            (
                ColorType::Rgb,
                BitDepth::Eight,
                vec![1, 2, 3, 4, 5, 6],
                [1, 2, 3, 255, 4, 5, 6, 255],
            ),
            (
                ColorType::Grayscale,
                BitDepth::Sixteen,
                vec![1, 0, 2, 0],
                [1, 1, 1, 255, 2, 2, 2, 255],
            ),
            (
                ColorType::Indexed,
                BitDepth::Eight,
                vec![1, 0],
                [4, 5, 6, 255, 1, 2, 3, 255],
            ),
        ] {
            let mut bytes = Vec::new();
            let mut encoder = Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(color);
            encoder.set_depth(depth);
            if color == ColorType::Indexed {
                encoder.set_palette(vec![1, 2, 3, 4, 5, 6]);
            }
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&data)
                .unwrap();
            assert_eq!(decode(&bytes).unwrap().rgba, expected);
        }
    }
}
