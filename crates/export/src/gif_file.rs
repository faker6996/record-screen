//! Writes a GIF. Screens mostly stand still, so every picture only holds the pixels that changed.

use std::{borrow::Cow, io::Write};

use gif::{DisposalMethod, Encoder, Frame, Repeat};

use crate::ClipError;

/// Video compression makes still areas flicker a little. Drawing that again would cost a lot of
/// space and nobody sees it.
const NOISE: u8 = 12;
/// One of the 256 colors stands for "not changed".
const MAX_COLORS: usize = 255;
const COLOR_KEYS: usize = 1 << 15;

pub(crate) struct GifFile<W: Write> {
    encoder: Encoder<W>,
    width: usize,
    height: usize,
    /// The pixels as last drawn. New ones are compared with these, so small changes add up.
    shown: Vec<u8>,
    /// Waits for its display time, which is known once the next picture differs.
    pending: Option<Frame<'static>>,
    pending_hundredths: u16,
    frame_hundredths: u16,
}

fn encoding_failed(error: impl std::fmt::Display) -> ClipError {
    ClipError::Failed(format!("Unable to write the GIF: {error}"))
}

fn color_key(pixel: &[u8]) -> usize {
    usize::from(pixel[0] >> 3) << 10 | usize::from(pixel[1] >> 3) << 5 | usize::from(pixel[2] >> 3)
}

impl<W: Write> GifFile<W> {
    pub(crate) fn new(
        target: W,
        width: u16,
        height: u16,
        frames_per_second: u16,
    ) -> Result<Self, ClipError> {
        let mut encoder = Encoder::new(target, width, height, &[]).map_err(encoding_failed)?;
        encoder
            .set_repeat(Repeat::Infinite)
            .map_err(encoding_failed)?;
        Ok(Self {
            encoder,
            width: usize::from(width),
            height: usize::from(height),
            shown: Vec::new(),
            pending: None,
            pending_hundredths: 0,
            frame_hundredths: 100 / frames_per_second,
        })
    }

    pub(crate) fn target(&self) -> &W {
        self.encoder.get_ref()
    }

    /// Adds a picture of RGB pixels.
    pub(crate) fn push(&mut self, pixels: &[u8]) -> Result<(), ClipError> {
        let is_first = self.shown.is_empty();
        if is_first {
            self.shown = pixels.to_vec();
        }
        let changed: Vec<bool> = pixels
            .chunks_exact(3)
            .zip(self.shown.chunks_exact(3))
            .map(|(new, old)| {
                is_first
                    || new
                        .iter()
                        .zip(old)
                        .any(|(new, old)| new.abs_diff(*old) > NOISE)
            })
            .collect();

        if let Some(frame) = self.changed_frame(pixels, &changed) {
            for ((old, new), _) in self
                .shown
                .chunks_exact_mut(3)
                .zip(pixels.chunks_exact(3))
                .zip(&changed)
                .filter(|(_, changed)| **changed)
            {
                old.copy_from_slice(new);
            }
            self.write_pending()?;
            self.pending = Some(frame);
        }
        self.pending_hundredths = self
            .pending_hundredths
            .saturating_add(self.frame_hundredths);
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Result<W, ClipError> {
        self.write_pending()?;
        self.encoder.into_inner().map_err(encoding_failed)
    }

    fn write_pending(&mut self) -> Result<(), ClipError> {
        if let Some(mut frame) = self.pending.take() {
            frame.delay = self.pending_hundredths;
            self.encoder.write_frame(&frame).map_err(encoding_failed)?;
        }
        self.pending_hundredths = 0;
        Ok(())
    }

    /// The smallest rectangle around the changed pixels, or `None` when nothing changed.
    fn changed_frame(&self, pixels: &[u8], changed: &[bool]) -> Option<Frame<'static>> {
        let rows = || changed.chunks_exact(self.width);
        let top = rows().position(|row| row.contains(&true))?;
        let bottom = rows().rposition(|row| row.contains(&true))?;
        let left = rows()
            .filter_map(|row| row.iter().position(|is| *is))
            .min()?;
        let right = rows()
            .filter_map(|row| row.iter().rposition(|is| *is))
            .max()?;
        debug_assert!(bottom < self.height);

        let area = || (top..=bottom).flat_map(|y| (left..=right).map(move |x| y * self.width + x));
        let palette = Palette::of(
            area()
                .filter(|index| changed[*index])
                .map(|index| &pixels[index * 3..index * 3 + 3]),
        );
        let unchanged = palette.colors.len() as u8;
        let buffer: Vec<u8> = area()
            .map(|index| match changed[index] {
                true => palette.indexes[color_key(&pixels[index * 3..index * 3 + 3])],
                false => unchanged,
            })
            .collect();
        let mut colors: Vec<u8> = palette.colors.concat();
        colors.extend([0, 0, 0]);
        Some(Frame {
            left: left as u16,
            top: top as u16,
            width: (right - left + 1) as u16,
            height: (bottom - top + 1) as u16,
            transparent: Some(unchanged),
            dispose: DisposalMethod::Keep,
            palette: Some(colors),
            buffer: Cow::Owned(buffer),
            ..Frame::default()
        })
    }
}

struct Palette {
    colors: Vec<[u8; 3]>,
    /// The color for every key that occurs.
    indexes: Vec<u8>,
}

/// All pixels with the same key.
#[derive(Clone, Copy)]
struct Shade {
    key: usize,
    count: u64,
    sums: [u64; 3],
}

impl Shade {
    fn channel(&self, channel: usize) -> usize {
        self.key >> (10 - 5 * channel) & 31
    }
}

impl Palette {
    /// Splits the colors at their median until every group can have a color of its own.
    fn of<'a>(pixels: impl Iterator<Item = &'a [u8]>) -> Self {
        let mut counted = vec![(0_u64, [0_u64; 3]); COLOR_KEYS];
        for pixel in pixels {
            let (count, sums) = &mut counted[color_key(pixel)];
            *count += 1;
            for (sum, value) in sums.iter_mut().zip(pixel) {
                *sum += u64::from(*value);
            }
        }
        let shades: Vec<Shade> = counted
            .into_iter()
            .enumerate()
            .filter(|(_, (count, _))| *count > 0)
            .map(|(key, (count, sums))| Shade { key, count, sums })
            .collect();

        let mut groups = if shades.len() <= MAX_COLORS {
            shades.iter().map(|shade| vec![*shade]).collect()
        } else {
            vec![shades]
        };
        while groups.len() < MAX_COLORS {
            // The group with the most pixels that are the furthest apart.
            let widest = groups
                .iter()
                .enumerate()
                .filter(|(_, group)| group.len() > 1)
                .max_by_key(|(_, group)| {
                    let count: u64 = group.iter().map(|shade| shade.count).sum();
                    count * widest_channel(group).1 as u64
                })
                .map(|(index, _)| index);
            let Some(widest) = widest else {
                break;
            };
            let mut group = groups.swap_remove(widest);
            let (channel, _) = widest_channel(&group);
            group.sort_by_key(|shade| shade.channel(channel));
            let half = group.iter().map(|shade| shade.count).sum::<u64>() / 2;
            let mut count = 0;
            let median = group
                .iter()
                .position(|shade| {
                    count += shade.count;
                    count > half
                })
                .unwrap_or(0)
                .clamp(1, group.len() - 1);
            groups.push(group.split_off(median));
            groups.push(group);
        }

        let mut indexes = vec![0; COLOR_KEYS];
        let mut colors = Vec::with_capacity(groups.len());
        for (index, group) in groups.iter().enumerate() {
            let count: u64 = group.iter().map(|shade| shade.count).sum();
            colors.push([0, 1, 2].map(|channel| {
                let sum: u64 = group.iter().map(|shade| shade.sums[channel]).sum();
                ((sum + count / 2) / count) as u8
            }));
            for shade in group {
                indexes[shade.key] = index as u8;
            }
        }
        Self { colors, indexes }
    }
}

/// The channel in which the colors differ the most, and by how much.
fn widest_channel(shades: &[Shade]) -> (usize, usize) {
    [0, 1, 2]
        .map(|channel| {
            let values = || shades.iter().map(|shade| shade.channel(channel));
            let width = values().max().unwrap_or(0) - values().min().unwrap_or(0);
            (channel, width)
        })
        .into_iter()
        .max_by_key(|(_, width)| *width)
        .unwrap_or((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All pictures as a viewer would show them, with their time in hundredths of a second.
    fn play(gif: &[u8]) -> Vec<(u16, Vec<u8>)> {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(gif).expect("read GIF");
        let width = usize::from(decoder.width());
        let mut screen = vec![0; width * usize::from(decoder.height()) * 3];
        let mut pictures = Vec::new();
        while let Some(frame) = decoder.read_next_frame().expect("read picture") {
            for (index, pixel) in frame.buffer.chunks_exact(4).enumerate() {
                let x = usize::from(frame.left) + index % usize::from(frame.width);
                let y = usize::from(frame.top) + index / usize::from(frame.width);
                if pixel[3] > 0 {
                    let position = (y * width + x) * 3;
                    screen[position..position + 3].copy_from_slice(&pixel[..3]);
                }
            }
            pictures.push((frame.delay, screen.clone()));
        }
        pictures
    }

    fn write(width: u16, height: u16, pictures: &[Vec<u8>]) -> Vec<u8> {
        let mut gif = GifFile::new(Vec::new(), width, height, 10).expect("start");
        for picture in pictures {
            gif.push(picture).expect("push");
        }
        gif.finish().expect("finish")
    }

    #[test]
    fn still_pictures_are_merged_and_changes_are_kept() {
        let white = vec![255; 8 * 4 * 3];
        let mut marked = white.clone();
        marked[(8 + 2) * 3..(8 + 4) * 3].copy_from_slice(&[200, 0, 0, 0, 0, 90]);
        let mut noisy = marked.clone();
        noisy[0] = 250;
        let gif = write(
            8,
            4,
            &[
                white.clone(),
                white.clone(),
                marked.clone(),
                noisy,
                white.clone(),
            ],
        );
        assert_eq!(play(&gif), [(20, white.clone()), (20, marked), (10, white)]);
    }

    #[test]
    fn many_colors_stay_close_to_the_original() {
        let picture: Vec<u8> = (0..64_u32 * 64)
            .flat_map(|index| [(index % 64 * 4) as u8, (index / 64 * 4) as u8, 128])
            .collect();
        let gif = write(64, 64, std::slice::from_ref(&picture));
        let shown = &play(&gif)[0].1;
        let furthest = picture.iter().zip(shown).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(furthest <= Some(16), "{furthest:?}");
    }
}
