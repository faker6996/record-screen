//! Runs `gst-launch-1.0`, which the recorder needs as well.

use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    os::{fd::AsRawFd, unix::process::CommandExt},
    process::{Child, ChildStdout, Command, Stdio},
    sync::{Mutex, PoisonError},
    thread::{self, JoinHandle},
};

use crate::ClipError;

/// Any of these reads what the app records.
const DECODERS: [&str; 6] = [
    "avdec_h264",
    "openh264dec",
    "nvh264dec",
    "vah264dec",
    "vaapih264dec",
    "v4l2h264dec",
];
/// Decoding in software gives the same result everywhere and leaves the graphics card to a
/// recording that may be running.
const PREFER_SOFTWARE: &str = "openh264dec:400,avdec_h264:500";

/// Whether an element is installed. Remembers the answer, because asking takes a moment.
fn is_installed(element: &str) -> bool {
    static KNOWN: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    *known
        .get_or_insert_default()
        .entry(element.to_string())
        .or_insert_with(|| {
            Command::new("gst-inspect-1.0")
                .args(["--exists", element])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        })
}

pub(crate) fn can_decode() -> bool {
    [
        "qtdemux",
        "decodebin",
        "videoconvert",
        "videoscale",
        "videorate",
    ]
    .into_iter()
    .all(is_installed)
        && DECODERS.into_iter().any(is_installed)
}

pub(crate) fn can_encode_mp4() -> bool {
    [
        "x264enc",
        "h264parse",
        "aacparse",
        "mp4mux",
        "progressreport",
    ]
    .into_iter()
    .all(is_installed)
}

/// The AAC encoder, and how many samples of silence it puts in front of the sound.
pub(crate) fn aac_encoder() -> Option<(&'static str, u32)> {
    [("voaacenc", 1_600), ("avenc_aac", 1_024)]
        .into_iter()
        .find(|(element, _)| is_installed(element))
}

/// A running pipeline. It is killed when dropped.
pub(crate) struct Pipeline {
    child: Child,
    messages: Option<JoinHandle<String>>,
}

impl Pipeline {
    /// Sends a file through the elements in the description, to another file or to the output.
    ///
    /// The files are passed on already open. `gst-launch-1.0` reads its arguments as one text, so
    /// quotes and other characters in a file name would confuse it.
    pub(crate) fn start(
        source: &File,
        description: &str,
        target: Option<&File>,
    ) -> Result<Self, ClipError> {
        let mut command = Command::new("gst-launch-1.0");
        command
            .args(["-q", "-e", "filesrc"])
            .arg(location(source))
            .arg("!")
            .args(description.split_whitespace())
            .arg("!");
        match target {
            Some(target) => command.arg("filesink").arg(location(target)),
            None => command.args(["fdsink", "fd=1"]),
        };
        command
            .env("GST_PLUGIN_FEATURE_RANK", PREFER_SOFTWARE)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let files = [Some(source), target].map(|file| file.map(AsRawFd::as_raw_fd));
        // SAFETY: these calls are allowed between fork and exec, and only affect the new process.
        unsafe {
            command.pre_exec(move || {
                for file in files.into_iter().flatten() {
                    libc::fcntl(file, libc::F_SETFD, 0);
                }
                // A recording that runs at the same time goes first.
                libc::setpriority(libc::PRIO_PROCESS, 0, 19);
                // Without this, a crash of the app would leave the encoder running.
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        let mut child = command
            .spawn()
            .map_err(|error| ClipError::Failed(format!("Unable to run GStreamer: {error}")))?;
        let messages = child.stderr.take().map(|mut stderr| {
            thread::spawn(move || {
                let mut messages = Vec::new();
                let _ = stderr.read_to_end(&mut messages);
                String::from_utf8_lossy(&messages).into_owned()
            })
        });
        Ok(Self { child, messages })
    }

    pub(crate) fn output(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
    }

    /// `false` while it is still running.
    pub(crate) fn has_finished(&mut self) -> Result<bool, ClipError> {
        match self.child.try_wait()? {
            None => Ok(false),
            Some(status) if status.success() => Ok(true),
            Some(_) => Err(self.failure()),
        }
    }

    pub(crate) fn wait(&mut self) -> Result<(), ClipError> {
        if self.child.wait()?.success() {
            Ok(())
        } else {
            Err(self.failure())
        }
    }

    fn failure(&mut self) -> ClipError {
        let messages = self
            .messages
            .take()
            .and_then(|messages| messages.join().ok())
            .unwrap_or_default();
        let reason = messages
            .lines()
            .find_map(|line| line.strip_prefix("ERROR: "))
            .unwrap_or("GStreamer stopped without saying why.");
        ClipError::Failed(format!("Unable to convert the video. {reason}"))
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn location(file: &File) -> String {
    format!("location=/proc/self/fd/{}", file.as_raw_fd())
}
