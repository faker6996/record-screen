//! Bug reports for recordings. Drafts live here and not in the launcher, because a hidden launcher
//! is released while the app keeps running.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use export::bug_report::{BugReport, to_markdown};
use serde::{Deserialize, Serialize};
use storage::{DisplayDetails, RecordingDetails, RecordingSource};
use tauri::{AppHandle, Manager};

use crate::{desktop_span, runtime_log};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Draft {
    title: String,
    steps: Vec<String>,
    expected: String,
    actual: String,
    app: String,
    os: String,
    display: String,
}

/// What the form shows for a recording.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Form {
    draft: Draft,
    /// `None` for recordings made before the details were kept.
    recorded: Option<RecordingSource>,
    recorder_version: Option<String>,
}

#[derive(Default)]
pub(crate) struct Drafts(Mutex<HashMap<PathBuf, Draft>>);

/// Remembers what `recording` is made on. A failure only costs the automatic part of a report.
pub(crate) fn remember_details(app: &AppHandle, recording: &Path, capture_target_id: &str) {
    let details = RecordingDetails {
        os: os_name(),
        displays: displays(app),
        source: source_of(capture_target_id),
        app_version: app.package_info().version.to_string(),
    };
    if let Err(error) = storage::save_recording_details(recording, &details) {
        runtime_log::log_runtime_error(&error.to_string());
    }
}

pub(crate) fn form_for(app: &AppHandle, recording: &Path) -> Form {
    let draft = app
        .state::<Drafts>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(recording)
        .cloned();
    form(draft, storage::load_recording_details(recording))
}

pub(crate) fn save_draft(app: &AppHandle, recording: PathBuf, draft: Draft) {
    app.state::<Drafts>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(recording, draft);
}

pub(crate) fn copy(recording: &Path, draft: Draft) -> Result<(), String> {
    let details = storage::load_recording_details(recording);
    screenshot::copy_text_to_clipboard(&markdown(draft, details))
        .map_err(|error| format!("Unable to copy the report: {error}"))
}

fn form(draft: Option<Draft>, details: Option<RecordingDetails>) -> Form {
    let draft = draft.unwrap_or_else(|| Draft {
        os: details
            .as_ref()
            .and_then(|details| details.os.clone())
            .unwrap_or_default(),
        display: details
            .as_ref()
            .map(|details| describe_displays(&details.displays))
            .unwrap_or_default(),
        ..Draft::default()
    });
    Form {
        draft,
        recorded: details.as_ref().map(|details| details.source),
        recorder_version: details.map(|details| details.app_version),
    }
}

fn markdown(draft: Draft, details: Option<RecordingDetails>) -> String {
    let recorded = details.as_ref().map(|details| {
        match details.source {
            RecordingSource::Desktop => "desktop",
            RecordingSource::Window => "window",
            RecordingSource::Region => "region",
        }
        .to_string()
    });
    to_markdown(&BugReport {
        title: draft.title,
        steps: draft.steps,
        expected: draft.expected,
        actual: draft.actual,
        app: draft.app,
        os: draft.os,
        display: draft.display,
        recorded,
        recorder_version: details.map(|details| details.app_version),
    })
}

fn describe_displays(displays: &[DisplayDetails]) -> String {
    displays
        .iter()
        .map(|display| {
            format!(
                "{} × {} at {}%",
                display.width, display.height, display.scale_percent
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn source_of(capture_target_id: &str) -> RecordingSource {
    if capture_target_id == capture::CUSTOM_REGION_TARGET_ID {
        RecordingSource::Region
    } else if capture_target_id.starts_with("window:") {
        RecordingSource::Window
    } else {
        RecordingSource::Desktop
    }
}

fn displays(app: &AppHandle) -> Vec<DisplayDetails> {
    desktop_span::monitor_areas(app)
        .unwrap_or_default()
        .iter()
        .map(|area| DisplayDetails {
            width: area.width,
            height: area.height,
            scale_percent: (area.scale_factor * 100.0).round() as u32,
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn os_name() -> Option<String> {
    let is_set = |key| std::env::var_os(key).is_some_and(|value| !value.is_empty());
    let session = if is_set("WAYLAND_DISPLAY") {
        Some("Wayland")
    } else if is_set("DISPLAY") {
        Some("X11")
    } else {
        None
    };
    let release = std::fs::read_to_string("/etc/os-release")
        .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();
    let name = linux_name(&release).unwrap_or_else(|| "Linux".to_string());
    Some(match session {
        Some(session) => format!("{name} ({session})"),
        None => name,
    })
}

#[cfg(target_os = "macos")]
fn os_name() -> Option<String> {
    let version = output_of(std::process::Command::new("sw_vers").arg("-productVersion"))?;
    Some(format!("macOS {version}"))
}

#[cfg(target_os = "windows")]
fn os_name() -> Option<String> {
    windows_name(&output_of(
        capture_windows::hidden_command("cmd").args(["/d", "/c", "ver"]),
    )?)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn os_name() -> Option<String> {
    None
}

#[cfg(not(target_os = "linux"))]
fn output_of(command: &mut std::process::Command) -> Option<String> {
    let output = command.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}

#[cfg(any(test, target_os = "linux"))]
fn linux_name(os_release: &str) -> Option<String> {
    let value = os_release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))?;
    let name = value.trim().trim_matches(['"', '\'']);
    (!name.is_empty()).then(|| name.to_string())
}

/// `ver` prints `Microsoft Windows [Version 10.0.22631.4317]`, with the word translated. Windows 11
/// still calls itself 10.0 and is told apart by its build number.
#[cfg(any(test, target_os = "windows"))]
fn windows_name(ver: &str) -> Option<String> {
    let version = ver
        .split(|character: char| !character.is_ascii_digit() && character != '.')
        .find(|part| part.split('.').filter(|number| !number.is_empty()).count() >= 3)?;
    let mut numbers = version.split('.');
    let major = numbers.next()?;
    let build: u32 = numbers.nth(1)?.parse().ok()?;
    let name = if major == "10" && build >= 22_000 {
        "11"
    } else {
        major
    };
    Some(format!("Windows {name} ({version})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn details() -> RecordingDetails {
        let display = |width, height, scale_percent| DisplayDetails {
            width,
            height,
            scale_percent,
        };
        RecordingDetails {
            os: Some("Ubuntu 26.04 LTS (X11)".into()),
            displays: vec![display(1920, 1080, 100), display(3840, 2160, 150)],
            source: RecordingSource::Region,
            app_version: "0.1.46".into(),
        }
    }

    #[test]
    fn a_new_form_starts_with_what_was_kept() {
        let form = form(None, Some(details()));
        assert_eq!(form.draft.os, "Ubuntu 26.04 LTS (X11)");
        assert_eq!(
            form.draft.display,
            "1920 × 1080 at 100%, 3840 × 2160 at 150%"
        );
        assert_eq!(form.recorded, Some(RecordingSource::Region));
    }

    #[test]
    fn a_draft_wins_over_what_was_kept() {
        let draft = Draft {
            title: "Crash".into(),
            os: "Edited".into(),
            ..Draft::default()
        };
        assert_eq!(form(Some(draft.clone()), Some(details())).draft, draft);
    }

    #[test]
    fn an_older_recording_says_nothing_about_this_computer() {
        let form = form(None, None);
        assert_eq!(form.draft, Draft::default());
        assert_eq!((form.recorded, form.recorder_version), (None, None));

        let draft = Draft {
            title: "Crash".into(),
            ..Draft::default()
        };
        assert_eq!(markdown(draft, None), "## Crash\n");
    }

    #[test]
    fn sources_are_told_apart_by_their_target() {
        for (target, source) in [
            (capture::FULL_DESKTOP_TARGET_ID, RecordingSource::Desktop),
            ("monitor:HDMI-1", RecordingSource::Desktop),
            ("window:0x3a00007", RecordingSource::Window),
            (capture::CUSTOM_REGION_TARGET_ID, RecordingSource::Region),
        ] {
            assert_eq!(source_of(target), source);
        }
    }

    #[test]
    fn reads_the_names_of_operating_systems() {
        let release = "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 26.04.1 LTS\"\nID=ubuntu\n";
        assert_eq!(linux_name(release).as_deref(), Some("Ubuntu 26.04.1 LTS"));
        assert_eq!(linux_name("NAME=x\n"), None);

        for (ver, name) in [
            (
                "\r\nMicrosoft Windows [Version 10.0.22631.4317]",
                "Windows 11 (10.0.22631.4317)",
            ),
            (
                "Microsoft Windows [versión 10.0.19045.5011]",
                "Windows 10 (10.0.19045.5011)",
            ),
        ] {
            assert_eq!(windows_name(ver).as_deref(), Some(name));
        }
        assert_eq!(windows_name("no version"), None);
    }
}
