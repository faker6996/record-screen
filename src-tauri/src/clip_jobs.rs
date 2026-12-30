//! Makes shorter copies of recordings, one at a time and in the background.

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use export::{ClipEditor, ClipError, JobControl, NewClip, TimeRange, clip_editor};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{emit_recent_sessions_refresh_request, runtime_log};

const EXIT_TIMEOUT: Duration = Duration::from_secs(3);

/// The running job, if any.
#[derive(Default)]
pub(crate) struct ClipJobs(Mutex<Option<JobControl>>);

impl ClipJobs {
    fn lock(&self) -> MutexGuard<'_, Option<JobControl>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Lets the next job start once dropped.
struct RunningJob<'a> {
    app: &'a AppHandle,
    control: JobControl,
}

impl<'a> RunningJob<'a> {
    fn begin(app: &'a AppHandle) -> Result<Self, String> {
        let jobs = app.state::<ClipJobs>();
        let mut job = jobs.lock();
        if job.is_some() {
            return Err("Another video is still being saved.".to_string());
        }
        let control = JobControl::default();
        *job = Some(control.clone());
        Ok(Self { app, control })
    }
}

impl Drop for RunningJob<'_> {
    fn drop(&mut self) {
        *self.app.state::<ClipJobs>().lock() = None;
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClipDetails {
    length_ms: u64,
    key_frames_ms: Vec<u64>,
    has_audio: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedClip {
    recording_path: String,
    start_ms: u64,
    end_ms: u64,
}

pub(crate) fn is_running(app: &AppHandle) -> bool {
    app.state::<ClipJobs>().lock().is_some()
}

pub(crate) fn cancel(app: &AppHandle) {
    if let Some(control) = app.state::<ClipJobs>().lock().as_ref() {
        control.cancel();
    }
}

/// An app that exits must not leave an unfinished file behind.
pub(crate) fn cancel_before_exit(app: &AppHandle) {
    cancel(app);
    let started_at = Instant::now();
    while is_running(app) && started_at.elapsed() < EXIT_TIMEOUT {
        thread::sleep(Duration::from_millis(20));
    }
}

/// `None` when this video cannot be edited on this computer.
pub(crate) fn details(recording: &Path) -> Option<ClipDetails> {
    match clip_editor()?.inspect(recording) {
        Ok(info) => Some(ClipDetails {
            length_ms: info.length.as_millis() as u64,
            key_frames_ms: info
                .key_frames
                .iter()
                .map(|time| time.as_millis() as u64)
                .collect(),
            has_audio: info.has_audio,
        }),
        Err(error) => {
            runtime_log::log_runtime_info(&format!("editing is not offered | {error}"));
            None
        }
    }
}

/// Returns `None` when the job was cancelled.
pub(crate) fn trim(
    app: &AppHandle,
    recording: &Path,
    start_ms: u64,
    end_ms: u64,
) -> Result<Option<SavedClip>, String> {
    run(
        app,
        recording,
        start_ms,
        end_ms,
        |editor, range, control| editor.trim(recording, range, control),
    )
}

fn run(
    app: &AppHandle,
    recording: &Path,
    start_ms: u64,
    end_ms: u64,
    make: impl FnOnce(&dyn ClipEditor, TimeRange, &JobControl) -> Result<NewClip, ClipError>,
) -> Result<Option<SavedClip>, String> {
    let editor = clip_editor().ok_or("Videos cannot be edited on this system yet.")?;
    let job = RunningJob::begin(app)?;
    let started_at = Instant::now();
    let result = editor.inspect(recording).and_then(|info| {
        let range = TimeRange::within(
            Duration::from_millis(start_ms),
            Duration::from_millis(end_ms),
            info.length,
        )?;
        make(editor, range, &job.control)
    });
    let clip = match result {
        Ok(clip) => clip,
        Err(ClipError::Cancelled) => return Ok(None),
        Err(error) => {
            runtime_log::log_runtime_error(&format!("unable to save a copy of a video | {error}"));
            return Err(error.to_string());
        }
    };
    if let Err(error) = storage::copy_recording_details(recording, &clip.path) {
        runtime_log::log_runtime_error(&error.to_string());
    }
    runtime_log::log_runtime_info(&format!(
        "saved a copy of a video | output={} | elapsed_ms={}",
        clip.path.display(),
        started_at.elapsed().as_millis()
    ));
    emit_recent_sessions_refresh_request(app);
    Ok(Some(SavedClip {
        recording_path: clip.path.display().to_string(),
        start_ms: clip.range.start.as_millis() as u64,
        end_ms: clip.range.end.as_millis() as u64,
    }))
}
