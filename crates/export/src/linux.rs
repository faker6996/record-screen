//! Editing on Linux.

use std::path::Path;

use crate::{
    ClipEditor, ClipError, ClipInfo, JobControl, NewClip, TimeRange,
    mp4::{Movie, StartAt},
    new_file::NewFile,
};

pub(crate) struct LinuxClipEditor;

impl ClipEditor for LinuxClipEditor {
    fn inspect(&self, source: &Path) -> Result<ClipInfo, ClipError> {
        Ok(Movie::open(source)?.info())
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mp4::tests::{test_directory, write_test_movie};
    use std::{fs, time::Duration};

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
