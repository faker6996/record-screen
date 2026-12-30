//! What can be made from a finished recording: a bug report, a shorter copy, a smaller copy.

pub mod bug_report;
mod clip;
#[cfg(target_os = "linux")]
mod gif_file;
#[cfg(target_os = "linux")]
mod gstreamer;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(test, target_os = "linux"))]
mod mp4;
#[cfg(target_os = "linux")]
mod new_file;

pub use clip::{
    ClipEditor, ClipError, ClipInfo, ExportFormat, JobControl, NewClip, Progress, SIZE_LIMIT,
    TimeRange, clip_editor,
};
