//! A file that only appears under its real name once it is complete.

use std::{
    fs::{self, File, OpenOptions},
    io::ErrorKind,
    path::{Path, PathBuf},
};

use crate::ClipError;

/// Removes the unfinished file when dropped, unless [`NewFile::finish`] was reached.
pub(crate) struct NewFile {
    unfinished: PathBuf,
    directory: PathBuf,
    stem: String,
    extension: &'static str,
}

impl NewFile {
    /// Prepares a file next to `source`, named after it.
    pub(crate) fn beside(
        source: &Path,
        suffix: &str,
        extension: &'static str,
    ) -> Result<(Self, File), ClipError> {
        let directory = source.parent().unwrap_or(Path::new(".")).to_path_buf();
        let name = source.file_stem().unwrap_or_default().to_string_lossy();
        let stem = format!("{name}-{suffix}");
        // Recent does not list files that end in `.part`.
        let unfinished = directory.join(format!(".{stem}-{}.part", std::process::id()));
        let _ = fs::remove_file(&unfinished);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&unfinished)
            .map_err(|error| ClipError::Failed(format!("Unable to write a new file: {error}")))?;
        let new_file = Self {
            unfinished,
            directory,
            stem,
            extension,
        };
        Ok((new_file, file))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.unfinished
    }

    /// Gives the file a name that is not taken yet.
    pub(crate) fn finish(self) -> Result<PathBuf, ClipError> {
        for attempt in 1.. {
            let name = match attempt {
                1 => format!("{}.{}", self.stem, self.extension),
                _ => format!("{}-{attempt}.{}", self.stem, self.extension),
            };
            let path = self.directory.join(name);
            // Unlike a rename, a link never replaces a file that appeared in the meantime.
            match fs::hard_link(&self.unfinished, &path) {
                Ok(()) => return Ok(path),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                // USB sticks often have no links.
                Err(_) if !path.exists() => {
                    fs::rename(&self.unfinished, &path)?;
                    return Ok(path);
                }
                Err(_) => {}
            }
        }
        unreachable!("an unbounded range always reaches an unused name")
    }
}

impl Drop for NewFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.unfinished);
    }
}
