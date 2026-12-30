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
    #[error("{0}")]
    Failed(String),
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewClip {
    pub path: PathBuf,
    /// The part of the source that the new file really holds.
    pub range: TimeRange,
}

/// Lets a running job be cancelled from another thread.
#[derive(Debug, Clone, Default)]
pub struct JobControl(Arc<AtomicBool>);

impl JobControl {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn check(&self) -> Result<(), ClipError> {
        if self.0.load(Ordering::SeqCst) {
            Err(ClipError::Cancelled)
        } else {
            Ok(())
        }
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
