//! Editing on Linux.

use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Read},
    path::{Path, PathBuf},
    process::ChildStdout,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    thread,
    time::Duration,
};

use crate::{
    ClipEditor, ClipError, ClipInfo, ExportFormat, JobControl, NewClip, Progress, SIZE_LIMIT,
    TimeRange,
    gif_file::GifFile,
    gstreamer::{self, Pipeline},
    mp4::{Movie, StartAt},
    new_file::NewFile,
};

/// Text stays readable at two thirds of its size, but not in a picture smaller than this.
const MIN_HEIGHT: u32 = 720;
/// Leaves room for what the bitrate does not include.
const VIDEO_SHARE: f64 = 0.94;
/// Sound that takes up more than this is encoded again.
const MAX_AUDIO_BYTES: u64 = SIZE_LIMIT / 5;
const SMALL_AUDIO_BITRATE: u32 = 64_000;
const AUDIO_RATE: u32 = 48_000;
/// Without a limit: the video encoder looks seconds ahead, and a full queue would stop the video as
/// well while it still needs more pictures. Sound is small.
const AUDIO_QUEUE: &str = "queue max-size-buffers=0 max-size-bytes=0 max-size-time=0";
/// The start of a pipeline: every picture, not scaled yet.
const VIDEO_SOURCE: &str = "qtdemux name=demux demux.video_0 ! queue ! decodebin \
     ! videoconvert ! videoscale method=lanczos ! videorate";
const POLL_INTERVAL: Duration = Duration::from_millis(50);

pub(crate) struct LinuxClipEditor;

/// One way to make a file. The next one gives a smaller result.
struct Attempt {
    is_scaled_down: bool,
    frames_per_second: u32,
    /// Lower is better. Text is still easy to read at 36.
    quantizer: u32,
    max_quantizer: u32,
}

const MP4_ATTEMPTS: [Attempt; 3] = [
    Attempt {
        is_scaled_down: false,
        frames_per_second: 30,
        quantizer: 23,
        max_quantizer: 32,
    },
    Attempt {
        is_scaled_down: false,
        frames_per_second: 15,
        quantizer: 30,
        max_quantizer: 36,
    },
    Attempt {
        is_scaled_down: true,
        frames_per_second: 10,
        quantizer: 30,
        max_quantizer: 36,
    },
];

/// Only the number and the size of the pictures make a GIF smaller.
struct GifAttempt {
    is_scaled_down: bool,
    frames_per_second: u16,
    /// Roughly how large the result is, compared to the first attempt.
    size: f64,
}

const GIF_ATTEMPTS: [GifAttempt; 4] = [
    GifAttempt {
        is_scaled_down: false,
        frames_per_second: 10,
        size: 1.0,
    },
    GifAttempt {
        is_scaled_down: false,
        frames_per_second: 5,
        size: 0.55,
    },
    GifAttempt {
        is_scaled_down: true,
        frames_per_second: 10,
        size: 0.5,
    },
    GifAttempt {
        is_scaled_down: true,
        frames_per_second: 5,
        size: 0.28,
    },
];
/// An attempt is skipped when the one before suggests that it exceeds the limit by this much.
const HOPELESS: f64 = 1.5;

enum Outcome {
    Fits,
    /// How much of the video fits, from 0 to 1, if that is known.
    TooLarge(Option<f64>),
}

/// What is encoded: the source, or the selected part of it.
struct Input {
    file: File,
    size: (u32, u32),
    frames_per_second: f64,
    length: Duration,
    audio_bytes: u64,
}

impl ClipEditor for LinuxClipEditor {
    fn inspect(&self, source: &Path) -> Result<ClipInfo, ClipError> {
        let movie = Movie::open(source)?;
        let mut formats = Vec::new();
        if gstreamer::can_decode() {
            if gstreamer::can_encode_mp4() {
                formats.push(ExportFormat::Mp4);
            }
            formats.push(ExportFormat::Gif);
        }
        Ok(ClipInfo {
            length: movie.length(),
            key_frames: movie.key_frames(),
            has_audio: movie.has_audio(),
            formats,
        })
    }

    fn trim(
        &self,
        source: &Path,
        range: TimeRange,
        control: &JobControl,
    ) -> Result<NewClip, ClipError> {
        let mut movie = Movie::open(source)?;
        let (new_file, mut file) = NewFile::beside(source, "trimmed", "mp4")?;
        let range = movie.copy_range(range, StartAt::KeyFrame, &mut file, control)?;
        drop(file);
        Ok(NewClip {
            path: new_file.finish()?,
            range,
        })
    }

    fn export(
        &self,
        source: &Path,
        range: TimeRange,
        format: ExportFormat,
        control: &JobControl,
    ) -> Result<NewClip, ClipError> {
        let mut movie = Movie::open(source)?;
        let is_whole = range.start.is_zero() && range.end >= movie.length();
        // GStreamer always starts at the beginning of a file, so a part becomes a file first.
        let (part, range) = if is_whole {
            (None, range)
        } else {
            let (part, mut file) = NewFile::beside(source, "part", "mp4")?;
            let range = movie.copy_range(range, StartAt::Exactly, &mut file, control)?;
            (Some(part), range)
        };
        let input = Input {
            file: File::open(part.as_ref().map_or(source, NewFile::path))?,
            size: movie.picture_size()?,
            frames_per_second: movie.frames_per_second(),
            length: range.length(),
            audio_bytes: movie.audio_bytes(range),
        };
        let path = match format {
            ExportFormat::Mp4 => export_mp4(source, &input, is_whole, control)?,
            ExportFormat::Gif => export_gif(source, &input, control)?,
        };
        Ok(NewClip { path, range })
    }
}

fn scaled((width, height): (u32, u32), is_scaled_down: bool) -> (u32, u32) {
    let target = if is_scaled_down {
        (height * 2 / 3).max(MIN_HEIGHT).min(height)
    } else {
        height
    };
    // H.264 stores colors for two by two pixels.
    let even = |side: u32| (side / 2 * 2).max(2);
    let width = u64::from(width) * u64::from(target) / u64::from(height);
    (even(width as u32), even(target))
}

/// The suggested length leaves some room, because the rest of a video is never quite the same.
fn too_large(input: &Input, share: Option<f64>) -> ClipError {
    ClipError::TooLarge(share.map(|share| input.length.mul_f64(share.clamp(0.0, 1.0) * 0.9)))
}

fn export_mp4(
    source: &Path,
    input: &Input,
    is_whole: bool,
    control: &JobControl,
) -> Result<PathBuf, ClipError> {
    let audio_encoder = gstreamer::aac_encoder().filter(|_| input.audio_bytes > MAX_AUDIO_BYTES);
    let audio_bytes = match audio_encoder {
        Some(_) => (input.length.as_secs_f64() * f64::from(SMALL_AUDIO_BITRATE) / 8.0) as u64,
        None => input.audio_bytes,
    };
    if audio_bytes >= SIZE_LIMIT {
        let share = SIZE_LIMIT as f64 / audio_bytes as f64 / 2.0;
        return Err(too_large(input, Some(share)));
    }
    let video_bits = (SIZE_LIMIT - audio_bytes) as f64 * 8.0 * VIDEO_SHARE;
    let bitrate = (video_bits / input.length.as_secs_f64().max(0.1) / 1000.0) as u32;
    // Encoding again would only make it worse.
    let source_bytes = fs::metadata(source)?.len();

    let mut share = None;
    for (index, attempt) in MP4_ATTEMPTS.iter().enumerate() {
        let (encoded, file) = NewFile::beside(source, "encoded", "mp4")?;
        let outcome = encode_mp4(
            input,
            attempt,
            bitrate.clamp(1, 100_000),
            audio_encoder.map(|(element, _)| element),
            &file,
            index + 1,
            control,
        )?;
        let encoded_bytes = file.metadata()?.len();
        if is_whole && source_bytes <= SIZE_LIMIT && encoded_bytes >= source_bytes {
            return rewrite(source, source, 0, control);
        }
        match outcome {
            Outcome::Fits => {
                let delay = audio_encoder.map_or(0, |(_, delay)| delay);
                return rewrite(encoded.path(), source, delay, control);
            }
            Outcome::TooLarge(fitting) => share = fitting,
        }
    }
    Err(too_large(input, share))
}

/// Moves the index to the front, so that websites can play the file while it loads, and takes the
/// silence out that the audio encoder added.
fn rewrite(
    from: &Path,
    source: &Path,
    audio_delay: u32,
    control: &JobControl,
) -> Result<PathBuf, ClipError> {
    let mut movie = Movie::open(from)?;
    movie.skip_audio_samples(audio_delay, AUDIO_RATE);
    let everything = TimeRange {
        start: Duration::ZERO,
        end: movie.length(),
    };
    let (new_file, mut file) = NewFile::beside(source, "small", "mp4")?;
    movie.copy_range(everything, StartAt::KeyFrame, &mut file, control)?;
    drop(file);
    new_file.finish()
}

fn encode_mp4(
    input: &Input,
    attempt: &Attempt,
    bitrate: u32,
    audio_encoder: Option<&str>,
    target: &File,
    number: usize,
    control: &JobControl,
) -> Result<Outcome, ClipError> {
    let (width, height) = scaled(input.size, attempt.is_scaled_down);
    let frames_per_second = attempt
        .frames_per_second
        .min(input.frames_per_second.round() as u32)
        .max(1);
    // Readable text matters more than the bitrate, so `qp-max` limits how bad it may look. The file
    // may get too large that way, which is noticed below.
    let mut description = format!(
        "{VIDEO_SOURCE} ! video/x-raw,format=I420,width={width},height={height},\
         framerate={frames_per_second}/1,pixel-aspect-ratio=1/1 ! queue \
         ! x264enc pass=qual quantizer={} qp-max={} bitrate={bitrate} vbv-buf-capacity=10000 \
         speed-preset=veryfast key-int-max={} \
         ! h264parse ! progressreport update-freq=1 ! queue ! mux.video_0",
        attempt.quantizer,
        attempt.max_quantizer,
        frames_per_second * 5,
    );
    if input.audio_bytes > 0 {
        let encode = audio_encoder.map_or(String::new(), |encoder| {
            format!(
                "! decodebin ! audioconvert ! audioresample \
                 ! audio/x-raw,rate={AUDIO_RATE},channels=1 \
                 ! {encoder} bitrate={SMALL_AUDIO_BITRATE}"
            )
        });
        description.push_str(&format!(
            " demux.audio_0 ! {AUDIO_QUEUE} {encode} ! aacparse ! queue ! mux.audio_0"
        ));
    }
    description.push_str(" mp4mux name=mux");
    let mut pipeline = Pipeline::start(&input.file, &description, Some(target))?;
    let percent = Arc::new(AtomicU8::new(0));
    if let Some(output) = pipeline.output() {
        let percent = Arc::clone(&percent);
        thread::spawn(move || follow_progress(output, &percent));
    }
    let mut reported = None;
    loop {
        control.check()?;
        let is_finished = pipeline.has_finished()?;
        let percent = percent.load(Ordering::Relaxed);
        let bytes = target.metadata()?.len();
        if bytes > SIZE_LIMIT {
            let share = match (is_finished, percent) {
                (true, _) => Some(SIZE_LIMIT as f64 / bytes as f64),
                (false, 0) => None,
                (false, percent) => Some(f64::from(percent) / 100.0),
            };
            return Ok(Outcome::TooLarge(share));
        }
        if is_finished {
            return Ok(Outcome::Fits);
        }
        if reported.replace(percent) != Some(percent) {
            control.report(Progress {
                percent,
                attempt: number,
            });
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Reads lines such as `progressreport0 (00:00:02): 7 / 60 seconds (11.7 %)`.
fn follow_progress(output: ChildStdout, percent: &AtomicU8) {
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        let value = line
            .rsplit_once('(')
            .and_then(|(_, end)| end.split('%').next())
            .and_then(|value| value.trim().parse::<f64>().ok());
        if let Some(value) = value {
            percent.store(value.clamp(0.0, 100.0) as u8, Ordering::Relaxed);
        }
    }
}

fn export_gif(source: &Path, input: &Input, control: &JobControl) -> Result<PathBuf, ClipError> {
    let mut share = None;
    // The size of the whole video as in the first attempt, in multiples of the limit.
    let mut expected_size = 0.0;
    let mut number = 0;
    for (index, attempt) in GIF_ATTEMPTS.iter().enumerate() {
        let is_last = index + 1 == GIF_ATTEMPTS.len();
        if !is_last && expected_size * attempt.size > HOPELESS {
            continue;
        }
        number += 1;
        let (new_file, file) = NewFile::beside(source, "small", "gif")?;
        let size = scaled(input.size, attempt.is_scaled_down);
        match encode_gif(
            input,
            size,
            attempt.frames_per_second,
            file,
            number,
            control,
        )? {
            Outcome::Fits => return new_file.finish(),
            Outcome::TooLarge(fitting) => {
                share = fitting;
                expected_size = 1.0 / fitting.unwrap_or(1.0).max(0.001) / attempt.size;
            }
        }
    }
    Err(too_large(input, share))
}

fn encode_gif(
    input: &Input,
    (width, height): (u32, u32),
    frames_per_second: u16,
    file: File,
    number: usize,
    control: &JobControl,
) -> Result<Outcome, ClipError> {
    let description = format!(
        "{VIDEO_SOURCE} ! video/x-raw,format=RGB,width={width},height={height},\
         framerate={frames_per_second}/1,pixel-aspect-ratio=1/1",
    );
    let mut pipeline = Pipeline::start(&input.file, &description, None)?;
    let mut output = pipeline
        .output()
        .ok_or_else(|| ClipError::Failed("Unable to read from GStreamer.".to_string()))?;

    let side = |side: u32| {
        u16::try_from(side)
            .map_err(|_| ClipError::Failed("The video is too large for a GIF.".to_string()))
    };
    let mut gif = GifFile::new(
        BufWriter::new(file),
        side(width)?,
        side(height)?,
        frames_per_second,
    )?;
    // GStreamer ends each row of RGB pixels at a multiple of four bytes.
    let row = width as usize * 3;
    let stored_row = row.next_multiple_of(4);
    let mut stored = vec![0; stored_row * height as usize];
    let mut pixels = Vec::with_capacity(row * height as usize);
    let expected = (input.length.as_secs_f64() * f64::from(frames_per_second)).max(1.0);
    let mut reported = None;
    for count in 0_u32.. {
        control.check()?;
        let share = (f64::from(count) / expected).min(1.0);
        if gif.target().get_ref().metadata()?.len() > SIZE_LIMIT {
            return Ok(Outcome::TooLarge(Some(share)));
        }
        let percent = (share * 100.0) as u8;
        if reported.replace(percent) != Some(percent) {
            control.report(Progress {
                percent,
                attempt: number,
            });
        }
        if !read_picture(&mut output, &mut stored)? {
            if count == 0 {
                pipeline.wait()?;
                return Err(ClipError::Failed(
                    "Unable to read any picture from the video.".to_string(),
                ));
            }
            break;
        }
        pixels.clear();
        for stored in stored.chunks_exact(stored_row) {
            pixels.extend_from_slice(&stored[..row]);
        }
        gif.push(&pixels)?;
    }
    pipeline.wait()?;
    let file = gif
        .finish()?
        .into_inner()
        .map_err(|error| ClipError::Failed(error.to_string()))?;
    let bytes = file.metadata()?.len();
    if bytes > SIZE_LIMIT {
        return Ok(Outcome::TooLarge(Some(SIZE_LIMIT as f64 / bytes as f64)));
    }
    Ok(Outcome::Fits)
}

/// Returns `false` at the end. A picture that is cut off counts as the end too; whether something
/// went wrong is told by how GStreamer exits.
fn read_picture(output: &mut ChildStdout, picture: &mut [u8]) -> Result<bool, ClipError> {
    match output.read_exact(picture) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error.into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::mp4::tests::{test_directory, write_test_movie};
    use std::{process::Command, sync::Mutex};

    fn range() -> TimeRange {
        TimeRange {
            start: Duration::from_secs(1),
            end: Duration::from_secs(3),
        }
    }

    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .expect("list files")
            .map(|entry| entry.expect("entry").file_name().to_string_lossy().into())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn copies_never_replace_a_file() {
        let directory = test_directory("names");
        let source = directory.join("clip.mp4");
        write_test_movie(&source);
        let before = fs::read(&source).expect("read");
        for _ in 0..2 {
            LinuxClipEditor
                .trim(&source, range(), &JobControl::default())
                .expect("trim");
        }
        assert_eq!(
            names(&directory),
            ["clip-trimmed-2.mp4", "clip-trimmed.mp4", "clip.mp4"]
        );
        assert_eq!(fs::read(&source).expect("read"), before);
        let _ = fs::remove_dir_all(directory);
    }

    /// Four seconds with sound, or `None` where GStreamer cannot make it.
    fn record(path: &Path) -> Option<()> {
        if !gstreamer::can_decode() || !gstreamer::can_encode_mp4() {
            return None;
        }
        let (audio_encoder, _) = gstreamer::aac_encoder()?;
        let description = format!(
            "videotestsrc num-buffers=120 pattern=ball ! video/x-raw,format=I420,width=322,height=242,framerate=30/1 \
             ! x264enc key-int-max=30 bframes=0 ! h264parse ! mux. \
             audiotestsrc num-buffers=188 ! audio/x-raw,rate=48000,channels=1 \
             ! {audio_encoder} ! aacparse ! mux. mp4mux name=mux ! filesink"
        );
        let status = Command::new("gst-launch-1.0")
            .arg("-q")
            .args(description.split_whitespace())
            .arg(format!("location={}", path.display()))
            .status();
        assert!(status.is_ok_and(|status| status.success()));
        Some(())
    }

    #[test]
    fn exports_the_selected_part() {
        let directory = test_directory("export");
        // Quotes and exclamation marks mean something to GStreamer.
        let source = directory.join("it's \"new\"!.mp4");
        let plain = directory.join("plain.mp4");
        if record(&plain).is_none() {
            eprintln!("skipped: GStreamer elements are missing");
            return;
        }
        fs::rename(&plain, &source).expect("rename");
        let before = fs::read(&source).expect("read");
        for format in [ExportFormat::Mp4, ExportFormat::Gif] {
            let clip = LinuxClipEditor
                .export(&source, range(), format, &JobControl::default())
                .expect("export");
            assert_eq!(clip.range, range());
            let size = fs::metadata(&clip.path).expect("size").len();
            assert!((1..SIZE_LIMIT).contains(&size));
            if format == ExportFormat::Mp4 {
                let info = LinuxClipEditor.inspect(&clip.path).expect("inspect");
                assert!(info.has_audio);
                assert!(info.length.abs_diff(range().length()) < Duration::from_millis(50));
            }
        }
        assert_eq!(
            names(&directory),
            [
                "it's \"new\"!-small.gif",
                "it's \"new\"!-small.mp4",
                "it's \"new\"!.mp4"
            ]
        );
        assert_eq!(fs::read(&source).expect("read"), before);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn every_way_to_encode_gets_to_the_end() {
        let directory = test_directory("attempts");
        let source = directory.join("clip.mp4");
        if record(&source).is_none() {
            eprintln!("skipped: GStreamer elements are missing");
            return;
        }
        let input = Input {
            file: File::open(&source).expect("open"),
            size: (322, 242),
            frames_per_second: 30.0,
            length: Duration::from_secs(4),
            audio_bytes: 1,
        };
        // With few pictures per second the encoder holds back several seconds of video. A queue for
        // the sound that is too short then stops everything.
        for attempt in &MP4_ATTEMPTS {
            for audio_encoder in [None, gstreamer::aac_encoder().map(|(element, _)| element)] {
                let target = File::create(directory.join("encoded.mp4")).expect("create");
                let control = JobControl::default();
                thread::spawn({
                    let control = control.clone();
                    move || {
                        thread::sleep(Duration::from_secs(20));
                        control.cancel();
                    }
                });
                let outcome =
                    encode_mp4(&input, attempt, 5_000, audio_encoder, &target, 1, &control);
                assert!(matches!(outcome, Ok(Outcome::Fits)), "{:?}", outcome.err());
            }
        }
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn cancelling_an_export_midway_leaves_only_the_original() {
        let directory = test_directory("cancel-export");
        let source = directory.join("clip.mp4");
        if record(&source).is_none() {
            eprintln!("skipped: GStreamer elements are missing");
            return;
        }
        let before = fs::read(&source).expect("read");
        for format in [ExportFormat::Mp4, ExportFormat::Gif] {
            // The first report comes while GStreamer runs.
            let running: Arc<Mutex<Option<JobControl>>> = Arc::default();
            let control = JobControl::new({
                let running = Arc::clone(&running);
                move |_| {
                    if let Some(control) = running.lock().expect("lock").as_ref() {
                        control.cancel();
                    }
                }
            });
            *running.lock().expect("lock") = Some(control.clone());
            assert_eq!(
                LinuxClipEditor.export(&source, range(), format, &control),
                Err(ClipError::Cancelled)
            );
            assert_eq!(names(&directory), ["clip.mp4"]);
        }
        assert_eq!(fs::read(&source).expect("read"), before);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn a_failed_export_leaves_only_the_original() {
        let directory = test_directory("failed-export");
        let source = directory.join("clip.mp4");
        if record(&source).is_none() {
            eprintln!("skipped: GStreamer elements are missing");
            return;
        }
        // The index stays intact, but there is no picture left to read.
        let mut bytes = fs::read(&source).expect("read");
        let samples = bytes
            .windows(4)
            .position(|name| name == b"mdat")
            .expect("samples");
        let size = u32::from_be_bytes(bytes[samples - 4..samples].try_into().expect("size"));
        bytes[samples + 4..samples - 4 + size as usize].fill(0xff);
        fs::write(&source, bytes).expect("write");
        for format in [ExportFormat::Mp4, ExportFormat::Gif] {
            let result = LinuxClipEditor.export(&source, range(), format, &JobControl::default());
            assert!(matches!(result, Err(ClipError::Failed(_))), "{result:?}");
            assert_eq!(names(&directory), ["clip.mp4"]);
        }
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn pictures_never_shrink_below_a_readable_size() {
        assert_eq!(scaled((1920, 1080), false), (1920, 1080));
        assert_eq!(scaled((1920, 1080), true), (1280, 720));
        assert_eq!(scaled((3840, 2160), true), (2560, 1440));
        assert_eq!(scaled((801, 601), true), (800, 600));
    }

    #[test]
    fn cancelling_leaves_only_the_original() {
        let directory = test_directory("cancel");
        let source = directory.join("clip.mp4");
        write_test_movie(&source);
        let before = fs::read(&source).expect("read");
        let control = JobControl::default();
        control.cancel();
        assert_eq!(
            LinuxClipEditor.trim(&source, range(), &control),
            Err(ClipError::Cancelled)
        );
        assert_eq!(names(&directory), ["clip.mp4"]);
        assert_eq!(fs::read(&source).expect("read"), before);
        let _ = fs::remove_dir_all(directory);
    }
}
