//! The part that every platform shares. A platform without a [`ClipEditor`] offers no editing.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use thiserror::Error;

/// The launcher sends milliseconds, so the end may be rounded past the last frame.
const END_TOLERANCE: Duration = Duration::from_millis(50);

/// What GitHub and many Jira sites accept: 10 MB, counted in the smaller, decimal megabytes.
pub const SIZE_LIMIT: u64 = 10_000_000;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ClipError {
    #[error("cancelled")]
    Cancelled,
    #[error("The end of the clip must come after its start.")]
    EmptyRange,
    #[error("The selected part goes past the end of the video.")]
    RangeTooLong,
    #[error("This video cannot be edited here: {0}")]
    Unsupported(String),
    #[error("{}", too_large(*.0))]
    TooLarge(Option<Duration>),
    #[error("{0}")]
    Failed(String),
}

/// Suggests a length that should fit, if there is anything to go by.
fn too_large(fitting: Option<Duration>) -> String {
    let advice = match fitting.map(|length| length.as_secs()) {
        Some(seconds) if seconds >= 1 => {
            let unit = if seconds == 1 { "second" } else { "seconds" };
            format!("Select about {seconds} {unit} or less and try again.")
        }
        _ => "Select a shorter part and try again.".to_string(),
    };
    format!("This does not fit into 10 MB with text that can still be read. {advice}")
}

impl From<std::io::Error> for ClipError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

/// A part of a video that lies within it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub start: Duration,
    pub end: Duration,
}

impl TimeRange {
    pub fn within(start: Duration, end: Duration, length: Duration) -> Result<Self, ClipError> {
        if end > length + END_TOLERANCE {
            return Err(ClipError::RangeTooLong);
        }
        let end = end.min(length);
        if start >= end {
            return Err(ClipError::EmptyRange);
        }
        Ok(Self { start, end })
    }

    pub fn length(&self) -> Duration {
        self.end - self.start
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipInfo {
    pub length: Duration,
    /// Where a copy can start without encoding the video again.
    pub key_frames: Vec<Duration>,
    pub has_audio: bool,
    /// What this computer can export the video to.
    pub formats: Vec<ExportFormat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Mp4,
    /// Without sound.
    Gif,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewClip {
    pub path: PathBuf,
    /// The part of the source that the new file really holds.
    pub range: TimeRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub percent: u8,
    /// Starts at 1 and grows when a result was too large and a smaller one is made.
    pub attempt: usize,
}

/// Lets a running job be cancelled and watched from other threads.
#[derive(Clone)]
pub struct JobControl {
    is_cancelled: Arc<AtomicBool>,
    on_progress: Arc<dyn Fn(Progress) + Send + Sync>,
}

impl Default for JobControl {
    fn default() -> Self {
        Self::new(|_| {})
    }
}

impl JobControl {
    pub fn new(on_progress: impl Fn(Progress) + Send + Sync + 'static) -> Self {
        Self {
            is_cancelled: Arc::default(),
            on_progress: Arc::new(on_progress),
        }
    }

    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::SeqCst);
    }

    pub fn check(&self) -> Result<(), ClipError> {
        if self.is_cancelled.load(Ordering::SeqCst) {
            Err(ClipError::Cancelled)
        } else {
            Ok(())
        }
    }

    pub fn report(&self, progress: Progress) {
        (self.on_progress)(progress);
    }
}

/// Every method leaves `source` untouched, and leaves no file behind when it fails.
pub trait ClipEditor: Send + Sync {
    fn inspect(&self, source: &Path) -> Result<ClipInfo, ClipError>;

    /// Copies a part of the video without encoding it again. It starts at the key frame at or
    /// before the start of `range`, which the result tells.
    fn trim(
        &self,
        source: &Path,
        range: TimeRange,
        control: &JobControl,
    ) -> Result<NewClip, ClipError>;

    /// Encodes a part of the video again so that it stays below [`SIZE_LIMIT`]. Fails with
    /// [`ClipError::TooLarge`] rather than making text unreadable.
    fn export(
        &self,
        source: &Path,
        range: TimeRange,
        format: ExportFormat,
        control: &JobControl,
    ) -> Result<NewClip, ClipError>;
}

/// `None` where editing has not been built yet.
pub fn clip_editor() -> Option<&'static dyn ClipEditor> {
    #[cfg(target_os = "linux")]
    return Some(&crate::linux::LinuxClipEditor);
    #[cfg(not(target_os = "linux"))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_that_is_too_large_comes_with_advice() {
        let message = |length| ClipError::TooLarge(length).to_string();
        assert!(message(Some(Duration::from_millis(24_900))).contains("about 24 seconds or less"));
        assert!(message(Some(Duration::from_millis(300))).contains("a shorter part"));
        assert!(message(None).contains("a shorter part"));
    }

    #[test]
    fn ranges_must_lie_within_the_video() {
        let ms = Duration::from_millis;
        let within = |start, end| TimeRange::within(ms(start), ms(end), ms(10_000));
        assert_eq!(within(4_000, 3_000), Err(ClipError::EmptyRange));
        assert_eq!(within(4_000, 4_000), Err(ClipError::EmptyRange));
        assert_eq!(within(0, 10_500), Err(ClipError::RangeTooLong));
        assert_eq!(within(10_001, 10_002), Err(ClipError::EmptyRange));
        assert_eq!(within(2_000, 10_001).map(|range| range.end), Ok(ms(10_000)));
    }
}
