//! `cargo run -p export --example trim -- video.mp4 2.4 7.9` tries a cut on a real video.

use std::{path::Path, time::Duration};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, start, end] = args.as_slice() else {
        panic!("usage: trim <video> <start> <end>");
    };
    let seconds = |text: &str| Duration::from_secs_f64(text.parse().expect("seconds"));
    let editor = export::clip_editor().expect("editing is not available on this platform");
    let info = editor.inspect(Path::new(source)).expect("inspect");
    println!(
        "length={:?} key_frames={} audio={}",
        info.length,
        info.key_frames.len(),
        info.has_audio
    );
    let range =
        export::TimeRange::within(seconds(start), seconds(end), info.length).expect("range");
    let clip = editor
        .trim(Path::new(source), range, &export::JobControl::default())
        .expect("trim");
    println!(
        "{} holds {:?} to {:?}",
        clip.path.display(),
        clip.range.start,
        clip.range.end
    );
}
