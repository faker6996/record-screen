//! Copies a part of an MP4 file without touching the encoded pictures and sound. `gst-launch-1.0`
//! cannot do this: it always plays a file from the start.
//!
//! An MP4 file lists every encoded picture and piece of sound (a "sample") with its position and
//! time. A part is made by copying some of the samples and writing a new list.

use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    ops::Range,
    path::Path,
    time::Duration,
};

use crate::{ClipError, JobControl, TimeRange};

/// Ten hours of video at 60 fps need about 50 MB.
const MAX_INDEX_BYTES: u64 = 512 * 1024 * 1024;
const MAX_SAMPLES: usize = 20_000_000;
/// Pictures and sound take turns in the file, so that players need not jump around.
const CHUNK_NANOS: i128 = 500_000_000;
const COPY_BUFFER: usize = 1024 * 1024;
const NANOS: i128 = 1_000_000_000;
/// The launcher counts in milliseconds, so a chosen key frame may lie slightly after the start.
const ROUNDING: i128 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartAt {
    /// The copy starts with the key frame, and nothing before the reported start is in the file.
    KeyFrame,
    /// Players skip the pictures between the key frame and the start, but they are in the file.
    /// Only for files that are encoded again afterwards.
    Exactly,
}

#[derive(Debug, Clone, Copy)]
struct Sample {
    offset: u64,
    size: u32,
    /// In the units of the track.
    duration: u32,
    decode_time: i64,
    /// From decoding to showing: pictures can be stored in another order than they are shown.
    show_delay: i32,
    is_key_frame: bool,
}

struct Track {
    is_video: bool,
    timescale: u32,
    /// The time in the track that is shown at `shown_at`.
    media_start: i64,
    shown_at: i128,
    samples: Vec<Sample>,
    /// Boxes that are copied, some with a new duration.
    tkhd: Vec<u8>,
    mdhd: Vec<u8>,
    hdlr: Vec<u8>,
    /// Everything in `minf` except the list of samples.
    media_header: Vec<u8>,
    stsd: Vec<u8>,
}

pub(crate) struct Movie {
    file: File,
    ftyp: Vec<u8>,
    mvhd: Vec<u8>,
    timescale: u32,
    tracks: Vec<Track>,
}

/// The samples of a track that go into the copy.
struct Selection<'a> {
    track: &'a Track,
    samples: Range<usize>,
    /// When the track starts and ends within the copy.
    shown_from: i128,
    shown_until: i128,
    /// How much of the first sample is skipped, in the units of the track.
    media_start: i64,
    /// Samples that are stored next to each other.
    chunks: Vec<Range<usize>>,
}

fn unsupported(reason: &str) -> ClipError {
    ClipError::Unsupported(reason.to_string())
}

fn damaged() -> ClipError {
    unsupported("the file is damaged or incomplete")
}

fn to_nanos(time: i64, timescale: u32) -> i128 {
    i128::from(time) * NANOS / i128::from(timescale)
}

fn from_nanos(nanos: i128, timescale: u32) -> i64 {
    ((nanos * i128::from(timescale) + NANOS / 2) / NANOS) as i64
}

fn to_duration(nanos: i128) -> Duration {
    Duration::from_nanos(nanos.max(0) as u64)
}

impl Track {
    fn shown_at(&self, sample: &Sample) -> i128 {
        self.shown_after(sample, 0)
    }

    fn shown_until(&self, sample: &Sample) -> i128 {
        self.shown_after(sample, sample.duration)
    }

    fn shown_after(&self, sample: &Sample, time: u32) -> i128 {
        let time = sample.decode_time + i64::from(sample.show_delay) + i64::from(time);
        self.shown_at + to_nanos(time - self.media_start, self.timescale)
    }

    fn end(&self) -> i128 {
        // Only the last few samples can be stored in another order.
        self.samples
            .iter()
            .rev()
            .take(64)
            .map(|sample| self.shown_until(sample))
            .max()
            .unwrap_or(0)
    }
}

impl Movie {
    pub(crate) fn open(path: &Path) -> Result<Self, ClipError> {
        let mut file = File::open(path)
            .map_err(|error| ClipError::Failed(format!("Unable to open the video: {error}")))?;
        let file_length = file.metadata()?.len();
        let mut ftyp = None;
        let mut moov = None;
        let mut position = 0;
        while position + 8 <= file_length {
            let (kind, header, size) = read_header(&mut file, position, file_length)?;
            match &kind {
                b"ftyp" | b"moov" => {
                    if size > MAX_INDEX_BYTES {
                        return Err(damaged());
                    }
                    let mut contents = vec![0; (size - header) as usize];
                    file.seek(SeekFrom::Start(position + header))?;
                    file.read_exact(&mut contents)?;
                    match &kind {
                        b"ftyp" => ftyp = Some(contents),
                        _ => moov = Some(contents),
                    }
                }
                b"moof" => return Err(unsupported("it is a fragmented MP4 file")),
                _ => {}
            }
            position += size;
        }
        let (Some(ftyp), Some(moov)) = (ftyp, moov) else {
            return Err(unsupported("it is not a complete MP4 file"));
        };
        if child(&moov, b"mvex")?.is_some() {
            return Err(unsupported("it is a fragmented MP4 file"));
        }

        let mvhd = required(&moov, b"mvhd")?.to_vec();
        let timescale = header_timescale(&mvhd)?;
        let mut tracks: Vec<Track> = Vec::new();
        for (kind, contents) in boxes(&moov)? {
            if kind == b"trak"
                && let Some(track) = read_track(contents, timescale, file_length)?
            {
                let has_video = tracks.iter().any(|other| other.is_video);
                if !(track.is_video && has_video) {
                    tracks.push(track);
                }
            }
        }
        if !tracks.iter().any(|track| track.is_video) {
            return Err(unsupported("it has no pictures"));
        }
        Ok(Self {
            file,
            ftyp,
            mvhd,
            timescale,
            tracks,
        })
    }

    fn video(&self) -> &Track {
        self.tracks
            .iter()
            .find(|track| track.is_video)
            .expect("open() only accepts files with pictures")
    }

    pub(crate) fn length(&self) -> Duration {
        to_duration(self.video().end())
    }

    pub(crate) fn key_frames(&self) -> Vec<Duration> {
        let video = self.video();
        video
            .samples
            .iter()
            .filter(|sample| sample.is_key_frame)
            .map(|sample| to_duration(video.shown_at(sample)))
            .collect()
    }

    pub(crate) fn has_audio(&self) -> bool {
        self.tracks.iter().any(|track| !track.is_video)
    }

    /// Width and height as shown, in whole pixels.
    pub(crate) fn picture_size(&self) -> Result<(u32, u32), ClipError> {
        let tkhd = &self.video().tkhd;
        let position = if tkhd.first() == Some(&1) { 88 } else { 76 };
        let size = (
            u32_at(tkhd, position)? >> 16,
            u32_at(tkhd, position + 4)? >> 16,
        );
        if size.0 == 0 || size.1 == 0 {
            return Err(damaged());
        }
        Ok(size)
    }

    pub(crate) fn frames_per_second(&self) -> f64 {
        self.video().samples.len() as f64 / self.length().as_secs_f64().max(0.001)
    }

    /// The size of the sound between two moments.
    pub(crate) fn audio_bytes(&self, range: TimeRange) -> u64 {
        let (start, end) = (range.start.as_nanos() as i128, range.end.as_nanos() as i128);
        self.tracks
            .iter()
            .filter(|track| !track.is_video)
            .flat_map(|track| track.samples.iter().map(move |sample| (track, sample)))
            .filter(|(track, sample)| (start..end).contains(&track.shown_at(sample)))
            .map(|(_, sample)| u64::from(sample.size))
            .sum()
    }

    /// Skips the silence that an audio encoder puts in front of the sound.
    pub(crate) fn skip_audio_samples(&mut self, count: u32, rate: u32) {
        for track in self.tracks.iter_mut().filter(|track| !track.is_video) {
            track.media_start += i64::from(count) * i64::from(track.timescale) / i64::from(rate);
        }
    }

    /// Writes a part of the video to `target` and returns which part that is.
    pub(crate) fn copy_range(
        &mut self,
        range: TimeRange,
        start_at: StartAt,
        target: &mut File,
        control: &JobControl,
    ) -> Result<TimeRange, ClipError> {
        let (requested_start, requested_end) =
            (range.start.as_nanos() as i128, range.end.as_nanos() as i128);
        let video = self.video();
        let first = video
            .samples
            .iter()
            .rposition(|sample| {
                sample.is_key_frame && video.shown_at(sample) <= requested_start + ROUNDING
            })
            .or_else(|| video.samples.iter().position(|sample| sample.is_key_frame))
            .ok_or_else(|| unsupported("it has no key frames"))?;
        let last = video
            .samples
            .iter()
            .rposition(|sample| video.shown_at(sample) < requested_end)
            .filter(|last| *last >= first)
            .ok_or(ClipError::EmptyRange)?;
        let key_frame = video.shown_at(&video.samples[first]);
        let samples_end = video.samples[first..=last]
            .iter()
            .map(|sample| video.shown_until(sample))
            .max()
            .unwrap_or(requested_end);
        let (start, end) = match start_at {
            StartAt::KeyFrame => (key_frame, samples_end),
            StartAt::Exactly => (
                requested_start.max(key_frame),
                requested_end.min(samples_end),
            ),
        };

        let mut selections = Vec::new();
        for track in &self.tracks {
            let samples = if track.is_video {
                first..last + 1
            } else {
                let from = track
                    .samples
                    .partition_point(|sample| track.shown_until(sample) <= start);
                let until = track
                    .samples
                    .partition_point(|sample| track.shown_at(sample) < end);
                from..until.max(from)
            };
            if samples.is_empty() {
                continue;
            }
            let first = &track.samples[samples.start];
            let first_shown = track.shown_at(first);
            let shown_from = first_shown.max(start);
            let shown_until = track.samples[samples.clone()]
                .iter()
                .map(|sample| track.shown_until(sample))
                .max()
                .unwrap_or(end)
                .min(end);
            selections.push(Selection {
                track,
                shown_from: shown_from - start,
                shown_until: shown_until - start,
                media_start: i64::from(first.show_delay)
                    + from_nanos(shown_from - first_shown, track.timescale),
                chunks: chunks_of(track, samples.clone()),
                samples,
            });
        }

        write_movie(self, &selections, end - start, target, control)?;
        Ok(TimeRange {
            start: to_duration(start),
            end: to_duration(end),
        })
    }
}

fn chunks_of(track: &Track, samples: Range<usize>) -> Vec<Range<usize>> {
    let mut chunks = Vec::new();
    let mut from = samples.start;
    for index in samples.clone() {
        let length = track.samples[index].decode_time - track.samples[from].decode_time;
        if to_nanos(length, track.timescale) >= CHUNK_NANOS {
            chunks.push(from..index);
            from = index;
        }
    }
    chunks.push(from..samples.end);
    chunks
}

// ---------- Reading ----------

fn read_header(
    file: &mut File,
    position: u64,
    file_length: u64,
) -> Result<([u8; 4], u64, u64), ClipError> {
    let mut header = [0; 8];
    file.seek(SeekFrom::Start(position))?;
    file.read_exact(&mut header)?;
    let kind = [header[4], header[5], header[6], header[7]];
    let (header_length, size) = match u32_at(&header, 0)? {
        0 => (8, file_length - position),
        1 => {
            let mut long = [0; 8];
            file.read_exact(&mut long).map_err(|_| damaged())?;
            (16, u64::from_be_bytes(long))
        }
        size => (8, u64::from(size)),
    };
    if size < header_length || size > file_length - position {
        return Err(damaged());
    }
    Ok((kind, header_length, size))
}

type NamedBox<'a> = (&'a [u8], &'a [u8]);

/// The boxes directly inside `contents`, by name.
fn boxes(mut contents: &[u8]) -> Result<Vec<NamedBox<'_>>, ClipError> {
    let mut found = Vec::new();
    // QuickTime ends some lists with four zero bytes.
    while contents.len() >= 8 {
        let (header, size) = match u32_at(contents, 0)? {
            0 => (8, contents.len()),
            1 => (
                16,
                usize::try_from(u64_at(contents, 8)?).map_err(|_| damaged())?,
            ),
            size => (8, size as usize),
        };
        if size < header || size > contents.len() {
            return Err(damaged());
        }
        found.push((&contents[4..8], &contents[header..size]));
        contents = &contents[size..];
    }
    Ok(found)
}

fn child<'a>(contents: &'a [u8], name: &[u8; 4]) -> Result<Option<&'a [u8]>, ClipError> {
    Ok(boxes(contents)?
        .into_iter()
        .find(|(kind, _)| kind == name)
        .map(|(_, contents)| contents))
}

fn required<'a>(contents: &'a [u8], name: &[u8; 4]) -> Result<&'a [u8], ClipError> {
    child(contents, name)?.ok_or_else(damaged)
}

fn u32_at(bytes: &[u8], position: usize) -> Result<u32, ClipError> {
    bytes
        .get(position..position + 4)
        .map(|bytes| u32::from_be_bytes(bytes.try_into().expect("four bytes")))
        .ok_or_else(damaged)
}

fn u64_at(bytes: &[u8], position: usize) -> Result<u64, ClipError> {
    Ok(u64::from(u32_at(bytes, position)?) << 32 | u64::from(u32_at(bytes, position + 4)?))
}

/// `mvhd` and `mdhd` start alike.
fn header_timescale(header: &[u8]) -> Result<u32, ClipError> {
    let position = if header.first() == Some(&1) { 20 } else { 12 };
    match u32_at(header, position)? {
        0 => Err(damaged()),
        timescale => Ok(timescale),
    }
}

/// The rows of a table: a version, the number of rows, then `width` numbers per row.
fn rows(table: &[u8], width: usize) -> Result<impl Iterator<Item = &[u8]>, ClipError> {
    let count = u32_at(table, 4)? as usize;
    let length = count.checked_mul(width * 4).ok_or_else(damaged)?;
    let rows = table.get(8..).and_then(|rows| rows.get(..length));
    Ok(rows.ok_or_else(damaged)?.chunks_exact(width * 4))
}

/// `None` for tracks without pictures or sound, such as time codes.
fn read_track(
    trak: &[u8],
    movie_timescale: u32,
    file_length: u64,
) -> Result<Option<Track>, ClipError> {
    let mdia = required(trak, b"mdia")?;
    let hdlr = required(mdia, b"hdlr")?;
    let is_video = match hdlr.get(8..12) {
        Some(b"vide") => true,
        Some(b"soun") => false,
        _ => return Ok(None),
    };
    let mdhd = required(mdia, b"mdhd")?;
    let minf = required(mdia, b"minf")?;
    let stbl = required(minf, b"stbl")?;
    let samples = read_samples(stbl, file_length)?;
    if samples.is_empty() {
        return Ok(None);
    }

    let mut media_header = Vec::new();
    for (kind, contents) in boxes(minf)? {
        if kind != b"stbl" {
            push_box(&mut media_header, kind, contents);
        }
    }
    let (media_start, delay) = match child(trak, b"edts")? {
        Some(edts) => read_edits(required(edts, b"elst")?)?,
        None => (0, 0),
    };
    Ok(Some(Track {
        is_video,
        timescale: header_timescale(mdhd)?,
        media_start,
        shown_at: to_nanos(delay, movie_timescale),
        samples,
        tkhd: required(trak, b"tkhd")?.to_vec(),
        mdhd: mdhd.to_vec(),
        hdlr: hdlr.to_vec(),
        media_header,
        stsd: required(stbl, b"stsd")?.to_vec(),
    }))
}

/// Where the track starts, and how long it waits before that.
fn read_edits(elst: &[u8]) -> Result<(i64, i64), ClipError> {
    let is_long = elst.first() == Some(&1);
    let mut delay = 0_i64;
    let mut media_start = None;
    for row in rows(elst, if is_long { 5 } else { 3 })? {
        let (length, start) = if is_long {
            (u64_at(row, 0)? as i64, u64_at(row, 8)? as i64)
        } else {
            (
                i64::from(u32_at(row, 0)?),
                i64::from(u32_at(row, 4)? as i32),
            )
        };
        match (start, media_start) {
            (-1, None) => delay = delay.checked_add(length).ok_or_else(damaged)?,
            (0.., None) => media_start = Some(start),
            _ => return Err(unsupported("it was already edited by another program")),
        }
    }
    Ok((media_start.unwrap_or(0), delay))
}

fn read_samples(stbl: &[u8], file_length: u64) -> Result<Vec<Sample>, ClipError> {
    let stsz = required(stbl, b"stsz")?;
    let (common_size, count) = (u32_at(stsz, 4)?, u32_at(stsz, 8)? as usize);
    if count > MAX_SAMPLES || (common_size == 0 && stsz.len() < 12 + count * 4) {
        return Err(damaged());
    }

    let chunk_offsets: Vec<u64> = match child(stbl, b"stco")? {
        Some(stco) => rows(stco, 1)?
            .map(|row| u32_at(row, 0).map(u64::from))
            .collect::<Result<_, _>>()?,
        None => rows(required(stbl, b"co64")?, 2)?
            .map(|row| u64_at(row, 0))
            .collect::<Result<_, _>>()?,
    };
    // Each row holds for all chunks up to the first chunk of the next row.
    let chunk_sizes: Vec<(usize, usize)> = rows(required(stbl, b"stsc")?, 3)?
        .map(|row| Ok((u32_at(row, 0)? as usize, u32_at(row, 4)? as usize)))
        .collect::<Result<_, ClipError>>()?;

    let mut samples = Vec::with_capacity(count);
    for (index, (first_chunk, samples_per_chunk)) in chunk_sizes.iter().enumerate() {
        let next_chunk = chunk_sizes
            .get(index + 1)
            .map_or(chunk_offsets.len() + 1, |(chunk, _)| *chunk);
        for chunk in *first_chunk..next_chunk {
            let mut offset = *chunk
                .checked_sub(1)
                .and_then(|chunk| chunk_offsets.get(chunk))
                .ok_or_else(damaged)?;
            for _ in 0..*samples_per_chunk {
                if samples.len() == count {
                    break;
                }
                let size = match common_size {
                    0 => u32_at(stsz, 12 + samples.len() * 4)?,
                    size => size,
                };
                samples.push(Sample {
                    offset,
                    size,
                    duration: 0,
                    decode_time: 0,
                    show_delay: 0,
                    is_key_frame: true,
                });
                offset = offset.checked_add(u64::from(size)).ok_or_else(damaged)?;
                if offset > file_length {
                    return Err(damaged());
                }
            }
        }
    }
    if samples.len() != count {
        return Err(damaged());
    }

    let mut index = 0;
    let mut decode_time = 0_i64;
    for row in rows(required(stbl, b"stts")?, 2)? {
        let (repeat, duration) = (u32_at(row, 0)? as usize, u32_at(row, 4)?);
        for sample in samples.iter_mut().skip(index).take(repeat) {
            sample.duration = duration;
            sample.decode_time = decode_time;
            decode_time += i64::from(duration);
        }
        index = index.saturating_add(repeat);
    }
    if index < count {
        return Err(damaged());
    }

    if let Some(ctts) = child(stbl, b"ctts")? {
        let mut index = 0_usize;
        for row in rows(ctts, 2)? {
            let (repeat, delay) = (u32_at(row, 0)? as usize, u32_at(row, 4)? as i32);
            for sample in samples.iter_mut().skip(index).take(repeat) {
                sample.show_delay = delay;
            }
            index = index.saturating_add(repeat);
        }
    }
    if let Some(stss) = child(stbl, b"stss")? {
        for sample in &mut samples {
            sample.is_key_frame = false;
        }
        for row in rows(stss, 1)? {
            let number = u32_at(row, 0)? as usize;
            if let Some(sample) = number
                .checked_sub(1)
                .and_then(|index| samples.get_mut(index))
            {
                sample.is_key_frame = true;
            }
        }
    }
    Ok(samples)
}

// ---------- Writing ----------

fn push_box(target: &mut Vec<u8>, kind: &[u8], contents: &[u8]) {
    target.extend_from_slice(&(contents.len() as u32 + 8).to_be_bytes());
    target.extend_from_slice(kind);
    target.extend_from_slice(contents);
}

/// A table of numbers behind a version byte.
fn push_table(target: &mut Vec<u8>, kind: &[u8], version: u8, rows: usize, numbers: &[u32]) {
    let mut contents = vec![version, 0, 0, 0];
    contents.extend_from_slice(&(rows as u32).to_be_bytes());
    for number in numbers {
        contents.extend_from_slice(&number.to_be_bytes());
    }
    push_box(target, kind, &contents);
}

/// `positions` are those of the duration in a short and in a long header.
fn with_duration(
    header: &[u8],
    positions: (usize, usize),
    duration: i64,
) -> Result<Vec<u8>, ClipError> {
    let mut header = header.to_vec();
    let bytes = if header.first() == Some(&1) {
        header
            .get_mut(positions.1..positions.1 + 8)
            .map(|bytes| bytes.copy_from_slice(&duration.to_be_bytes()))
    } else {
        header
            .get_mut(positions.0..positions.0 + 4)
            .map(|bytes| bytes.copy_from_slice(&(duration as u32).to_be_bytes()))
    };
    bytes.ok_or_else(damaged)?;
    Ok(header)
}

/// Rows of a count and a value that repeats that often.
fn run_lengths(values: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut rows: Vec<u32> = Vec::new();
    for value in values {
        match rows.as_mut_slice() {
            [.., count, last] if *last == value => *count += 1,
            _ => rows.extend([1, value]),
        }
    }
    rows
}

fn track_box(
    selection: &Selection<'_>,
    movie_timescale: u32,
    offsets: &[u64],
) -> Result<Vec<u8>, ClipError> {
    let track = selection.track;
    let samples = &track.samples[selection.samples.clone()];
    let delay = from_nanos(selection.shown_from, movie_timescale);
    let length = from_nanos(
        selection.shown_until - selection.shown_from,
        movie_timescale,
    );
    let media_length: i64 = samples
        .iter()
        .map(|sample| i64::from(sample.duration))
        .sum();

    let mut stbl = Vec::new();
    push_box(&mut stbl, b"stsd", &track.stsd);
    let durations = run_lengths(samples.iter().map(|sample| sample.duration));
    push_table(&mut stbl, b"stts", 0, durations.len() / 2, &durations);
    if samples.iter().any(|sample| sample.show_delay != 0) {
        let delays = run_lengths(samples.iter().map(|sample| sample.show_delay as u32));
        let version = u8::from(samples.iter().any(|sample| sample.show_delay < 0));
        push_table(&mut stbl, b"ctts", version, delays.len() / 2, &delays);
    }
    if !samples.iter().all(|sample| sample.is_key_frame) {
        let key_frames: Vec<u32> = (1..)
            .zip(samples)
            .filter(|(_, sample)| sample.is_key_frame)
            .map(|(number, _)| number)
            .collect();
        push_table(&mut stbl, b"stss", 0, key_frames.len(), &key_frames);
    }
    let mut chunk_sizes: Vec<u32> = Vec::new();
    for (number, chunk) in (1..).zip(&selection.chunks) {
        if chunk_sizes.iter().rev().nth(1) != Some(&(chunk.len() as u32)) {
            chunk_sizes.extend([number, chunk.len() as u32, 1]);
        }
    }
    push_table(&mut stbl, b"stsc", 0, chunk_sizes.len() / 3, &chunk_sizes);
    let mut sizes = vec![samples.len() as u32];
    sizes.extend(samples.iter().map(|sample| sample.size));
    // The common size, zero here, takes the place of the number of rows.
    push_table(&mut stbl, b"stsz", 0, 0, &sizes);
    let offset_numbers: Vec<u32> = offsets
        .iter()
        .flat_map(|offset| [(offset >> 32) as u32, *offset as u32])
        .collect();
    push_table(&mut stbl, b"co64", 0, offsets.len(), &offset_numbers);

    let mut minf = track.media_header.clone();
    push_box(&mut minf, b"stbl", &stbl);

    let mut mdia = Vec::new();
    let mdhd = with_duration(&track.mdhd, (16, 24), media_length)?;
    push_box(&mut mdia, b"mdhd", &mdhd);
    push_box(&mut mdia, b"hdlr", &track.hdlr);
    push_box(&mut mdia, b"minf", &minf);

    let mut edits = Vec::new();
    let mut push_edit = |length: i64, start: i64| {
        for number in [length, start] {
            edits.extend([(number >> 32) as u32, number as u32]);
        }
        edits.push(0x0001_0000);
    };
    if delay > 0 {
        push_edit(delay, -1);
    }
    push_edit(length, selection.media_start);
    let mut elst = Vec::new();
    push_table(&mut elst, b"elst", 1, edits.len() / 5, &edits);

    let mut trak = Vec::new();
    let tkhd = with_duration(&track.tkhd, (20, 28), delay + length)?;
    push_box(&mut trak, b"tkhd", &tkhd);
    push_box(&mut trak, b"edts", &elst);
    push_box(&mut trak, b"mdia", &mdia);
    Ok(trak)
}

fn write_movie(
    movie: &Movie,
    selections: &[Selection<'_>],
    length: i128,
    target: &mut File,
    control: &JobControl,
) -> Result<(), ClipError> {
    // All chunks in the order in which they are played.
    let mut order: Vec<(i128, usize, usize)> = Vec::new();
    for (index, selection) in selections.iter().enumerate() {
        for (chunk, samples) in selection.chunks.iter().enumerate() {
            let first = &selection.track.samples[samples.start];
            order.push((selection.track.shown_at(first), index, chunk));
        }
    }
    order.sort_unstable();

    let mvhd = with_duration(&movie.mvhd, (16, 24), from_nanos(length, movie.timescale))?;
    let index_with = |offsets: &[Vec<u64>]| -> Result<Vec<u8>, ClipError> {
        let mut moov = Vec::new();
        push_box(&mut moov, b"mvhd", &mvhd);
        for (selection, offsets) in selections.iter().zip(offsets) {
            push_box(
                &mut moov,
                b"trak",
                &track_box(selection, movie.timescale, offsets)?,
            );
        }
        Ok(moov)
    };
    let mut offsets: Vec<Vec<u64>> = selections
        .iter()
        .map(|selection| vec![0; selection.chunks.len()])
        .collect();
    // The index comes first, so its size decides where the samples are. That does not depend on
    // the offsets in it.
    let start = (movie.ftyp.len() + 8 + index_with(&offsets)?.len() + 8 + 16) as u64;
    let mut position = start;
    for (_, index, chunk) in &order {
        offsets[*index][*chunk] = position;
        let selection = &selections[*index];
        position += selection.track.samples[selection.chunks[*chunk].clone()]
            .iter()
            .map(|sample| u64::from(sample.size))
            .sum::<u64>();
    }

    let mut head = Vec::new();
    push_box(&mut head, b"ftyp", &movie.ftyp);
    push_box(&mut head, b"moov", &index_with(&offsets)?);
    head.extend_from_slice(&1_u32.to_be_bytes());
    head.extend_from_slice(b"mdat");
    head.extend_from_slice(&(position - start + 16).to_be_bytes());

    let mut writer = BufWriter::with_capacity(COPY_BUFFER, target);
    writer.write_all(&head)?;
    let mut reader = BufReader::with_capacity(COPY_BUFFER, &movie.file);
    let mut read_position = None;
    for (_, index, chunk) in &order {
        control.check()?;
        let selection = &selections[*index];
        for sample in &selection.track.samples[selection.chunks[*chunk].clone()] {
            if read_position != Some(sample.offset) {
                match read_position {
                    // Keeps what has been read already, unlike `seek`.
                    Some(from) => reader.seek_relative(sample.offset as i64 - from as i64)?,
                    None => _ = reader.seek(SeekFrom::Start(sample.offset))?,
                }
            }
            let size = u64::from(sample.size);
            if std::io::copy(&mut reader.by_ref().take(size), &mut writer)? != size {
                return Err(damaged());
            }
            read_position = Some(sample.offset + size);
        }
    }
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    pub(crate) fn test_directory(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("record-screen-clip-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).expect("create test directory");
        directory
    }

    fn header(timescale: u32, length: usize) -> Vec<u8> {
        let mut header = vec![0; length];
        header[12..16].copy_from_slice(&timescale.to_be_bytes());
        header
    }

    /// Every sample holds its own number, so a copy shows which samples it took.
    fn track(is_video: bool, count: u32, timescale: u32, duration: u32, from: u64) -> Track {
        let mut hdlr = vec![0; 24];
        hdlr[8..12].copy_from_slice(if is_video { b"vide" } else { b"soun" });
        Track {
            is_video,
            timescale,
            media_start: 0,
            shown_at: 0,
            samples: (0..count)
                .map(|index| Sample {
                    offset: from + u64::from(index) * 4,
                    size: 4,
                    duration,
                    decode_time: i64::from(index) * i64::from(duration),
                    show_delay: 0,
                    is_key_frame: !is_video || index % 30 == 0,
                })
                .collect(),
            tkhd: vec![0; 84],
            mdhd: header(timescale, 24),
            hdlr,
            media_header: Vec::new(),
            stsd: vec![0; 8],
        }
    }

    /// Four seconds at 30 fps with a key frame every second, and sound in pieces of 1024.
    pub(crate) fn write_test_movie(path: &Path) {
        let samples = path.with_extension("samples");
        let numbers = (0..120).chain(1_000..1_188_u32);
        fs::write(
            &samples,
            numbers.flat_map(u32::to_be_bytes).collect::<Vec<_>>(),
        )
        .expect("write samples");
        let mut movie = Movie {
            file: File::open(&samples).expect("open samples"),
            ftyp: b"isom\0\0\0\0".to_vec(),
            mvhd: header(1_000, 100),
            timescale: 1_000,
            tracks: vec![
                track(true, 120, 30, 1, 0),
                track(false, 188, 48_000, 1_024, 480),
            ],
        };
        let everything = TimeRange {
            start: Duration::ZERO,
            end: Duration::from_secs(10),
        };
        let mut file = File::create(path).expect("create test movie");
        movie
            .copy_range(
                everything,
                StartAt::KeyFrame,
                &mut file,
                &JobControl::default(),
            )
            .expect("write test movie");
        fs::remove_file(samples).expect("remove samples");
    }

    fn numbers(path: &Path, track: &Track) -> Vec<u32> {
        let contents = fs::read(path).expect("read movie");
        track
            .samples
            .iter()
            .map(|sample| u32_at(&contents, sample.offset as usize).expect("sample"))
            .collect()
    }

    fn copy(name: &str, start: u64, end: u64, start_at: StartAt) -> (PathBuf, TimeRange, Movie) {
        let directory = test_directory(name);
        let (source, target) = (directory.join("source.mp4"), directory.join("copy.mp4"));
        write_test_movie(&source);
        let range = TimeRange {
            start: Duration::from_millis(start),
            end: Duration::from_millis(end),
        };
        let mut file = File::create(&target).expect("create copy");
        let range = Movie::open(&source)
            .expect("open source")
            .copy_range(range, start_at, &mut file, &JobControl::default())
            .expect("copy");
        let movie = Movie::open(&target).expect("open copy");
        (target, range, movie)
    }

    #[test]
    fn a_copy_starts_at_the_key_frame_and_keeps_the_sound_in_step() {
        let (path, range, movie) = copy("key-frame", 1_500, 2_500, StartAt::KeyFrame);
        assert_eq!(range.start, Duration::from_secs(1));
        assert_eq!(range.end, Duration::from_millis(2_500));
        assert_eq!(movie.length(), Duration::from_millis(1_500));
        assert_eq!(movie.key_frames(), [0, 1].map(Duration::from_secs));

        let [video, sound] = movie.tracks.as_slice() else {
            panic!("both tracks are copied");
        };
        assert_eq!(numbers(&path, video), (30..75).collect::<Vec<_>>());
        // Sound number 46 plays from 0.981 s to 1.003 s, so 19 ms of it are skipped.
        let heard = numbers(&path, sound);
        assert_eq!((heard[0], heard.last()), (1_046, Some(&1_117)));
        let first = sound.shown_at(&sound.samples[0]);
        assert!((first + 18_666_667).abs() < 100_000, "{first}");
        let _ = fs::remove_dir_all(path.parent().expect("directory"));
    }

    #[test]
    fn a_key_frame_chosen_in_whole_milliseconds_is_not_missed() {
        let (path, range, _) = copy("rounding", 1_999, 3_000, StartAt::KeyFrame);
        assert_eq!(range.start, Duration::from_secs(2));
        let _ = fs::remove_dir_all(path.parent().expect("directory"));
    }

    #[test]
    fn an_exact_start_skips_what_comes_after_the_key_frame() {
        let (path, range, movie) = copy("exact", 1_500, 2_500, StartAt::Exactly);
        assert_eq!(range.start, Duration::from_millis(1_500));
        assert_eq!(numbers(&path, &movie.tracks[0])[0], 30);
        assert_eq!(
            movie.tracks[0].shown_at(&movie.tracks[0].samples[15]),
            0,
            "the picture at 1.5 s is the first to be seen"
        );
        let _ = fs::remove_dir_all(path.parent().expect("directory"));
    }

    #[test]
    fn damaged_files_are_refused() {
        let directory = test_directory("damaged");
        let (source, damaged) = (directory.join("source.mp4"), directory.join("damaged.mp4"));
        write_test_movie(&source);
        let contents = fs::read(&source).expect("read");
        for length in [0, 4, 20, contents.len() / 2, contents.len() - 1] {
            fs::write(&damaged, &contents[..length]).expect("write");
            assert!(
                Movie::open(&damaged).is_err(),
                "cut off after {length} bytes"
            );
        }
        // Whatever a changed byte does, it must not crash the app or write outside the copy.
        let index_length = contents.len() - 308 * 4;
        for position in 0..index_length {
            let mut contents = contents.clone();
            contents[position] ^= 0xff;
            fs::write(&damaged, contents).expect("write");
            if let Ok(mut movie) = Movie::open(&damaged) {
                let range = TimeRange {
                    start: Duration::from_secs(1),
                    end: Duration::from_secs(2),
                };
                let mut file = File::create(directory.join("copy.mp4")).expect("create");
                let _ =
                    movie.copy_range(range, StartAt::KeyFrame, &mut file, &JobControl::default());
            }
        }
        let _ = fs::remove_dir_all(directory);
    }
}
