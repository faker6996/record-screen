//! What the computer looked like when a recording was made. Kept in the app's own folder, so that
//! no extra files appear next to the videos.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::{Deserialize, Serialize};

use crate::{StorageError, app_config_directory};

const FILE_NAME: &str = "recordings.json";
/// The oldest entries go first. Recent lists far fewer recordings than this.
const MAX_ENTRIES: usize = 1_000;

/// Held while the file is read and written again.
static WRITING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RecordingSource {
    Desktop,
    Window,
    Region,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DisplayDetails {
    pub width: u32,
    pub height: u32,
    pub scale_percent: u32,
}

/// Never holds window titles, or the names of the user and the computer: it ends up in reports.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecordingDetails {
    pub os: Option<String>,
    pub displays: Vec<DisplayDetails>,
    pub source: RecordingSource,
    pub app_version: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    path: PathBuf,
    details: RecordingDetails,
}

/// `None` for recordings made before the details were kept.
pub fn load_recording_details(recording: &Path) -> Option<RecordingDetails> {
    load_from(&app_config_directory(), recording)
}

pub fn save_recording_details(
    recording: &Path,
    details: &RecordingDetails,
) -> Result<(), StorageError> {
    save_to(&app_config_directory(), recording, details)
}

/// Gives a video made from `source` the details of `source`, if there are any.
pub fn copy_recording_details(source: &Path, copy: &Path) -> Result<(), StorageError> {
    match load_recording_details(source) {
        Some(details) => save_recording_details(copy, &details),
        None => Ok(()),
    }
}

/// The same file can be reached through different folders, for example through a link.
fn lookup_path(recording: &Path) -> PathBuf {
    let folder = recording
        .parent()
        .and_then(|folder| fs::canonicalize(folder).ok());
    match (folder, recording.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => recording.to_path_buf(),
    }
}

/// Entries that cannot be read are skipped, so that one of them does not cost all the others.
fn read_entries(file: &Path) -> Vec<Entry> {
    let Ok(contents) = fs::read_to_string(file) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<serde_json::Value>>(&contents)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|entry| serde_json::from_value(entry).ok())
        .collect()
}

fn load_from(directory: &Path, recording: &Path) -> Option<RecordingDetails> {
    let path = lookup_path(recording);
    read_entries(&directory.join(FILE_NAME))
        .into_iter()
        .find(|entry| entry.path == path)
        .map(|entry| entry.details)
}

fn save_to(
    directory: &Path,
    recording: &Path,
    details: &RecordingDetails,
) -> Result<(), StorageError> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    fs::create_dir_all(directory).map_err(StorageError::CreateConfigDirectory)?;
    let file = directory.join(FILE_NAME);
    let path = lookup_path(recording);

    let mut entries = read_entries(&file);
    entries.retain(|entry| entry.path != path);
    entries.push(Entry {
        path,
        details: details.clone(),
    });
    let surplus = entries.len().saturating_sub(MAX_ENTRIES);
    entries.drain(..surplus);

    let payload = serde_json::to_string(&entries).map_err(StorageError::SerializeSettings)?;
    // A crash halfway through must not cost the details of every recording.
    let unfinished = directory.join(format!("{FILE_NAME}.tmp"));
    fs::write(&unfinished, payload)
        .and_then(|()| fs::rename(&unfinished, &file))
        .map_err(StorageError::WriteRecordingDetails)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_directory(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "record-screen-details-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).expect("create test directory");
        directory
    }

    fn details(version: &str) -> RecordingDetails {
        RecordingDetails {
            os: Some("Ubuntu 26.04 LTS (X11)".into()),
            displays: vec![DisplayDetails {
                width: 1920,
                height: 1080,
                scale_percent: 125,
            }],
            source: RecordingSource::Region,
            app_version: version.into(),
        }
    }

    #[test]
    fn older_recordings_have_no_details() {
        let directory = test_directory("older");
        let recording = directory.join("old.mp4");
        assert_eq!(load_from(&directory, &recording), None);

        save_to(&directory, &directory.join("new.mp4"), &details("1.0.0")).expect("save");
        assert_eq!(load_from(&directory, &recording), None);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn details_survive_a_round_trip_and_are_replaced() {
        let directory = test_directory("round-trip");
        let recording = directory.join("ghi hình.mp4");
        save_to(&directory, &recording, &details("1.0.0")).expect("save");
        save_to(&directory, &recording, &details("1.1.0")).expect("save again");
        assert_eq!(load_from(&directory, &recording), Some(details("1.1.0")));
        assert_eq!(read_entries(&directory.join(FILE_NAME)).len(), 1);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn unreadable_entries_do_not_hide_the_others() {
        let directory = test_directory("unreadable");
        let recording = directory.join("clip.mp4");
        save_to(&directory, &recording, &details("1.0.0")).expect("save");
        let file = directory.join(FILE_NAME);
        let contents = fs::read_to_string(&file).expect("read");
        fs::write(&file, contents.replacen('[', r#"[{"path":1},"#, 1)).expect("write");
        assert_eq!(load_from(&directory, &recording), Some(details("1.0.0")));
        let _ = fs::remove_dir_all(directory);
    }
}
