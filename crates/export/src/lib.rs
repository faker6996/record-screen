//! What can be made from a finished recording: a bug report, a shorter copy, a smaller copy.

pub mod bug_report;
mod clip;
#[cfg(any(test, target_os = "linux"))]
mod linux;
#[cfg(any(test, target_os = "linux"))]
mod mp4;
#[cfg(any(test, target_os = "linux"))]
mod new_file;

pub use clip::{ClipEditor, ClipError, ClipInfo, JobControl, NewClip, TimeRange, clip_editor};
