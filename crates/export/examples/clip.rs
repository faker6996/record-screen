//! Tries the clip editor on a real video:
//! `cargo run --release -p export --example clip -- trim|mp4|gif video.mp4 2.4 7.9`

use std::{
    path::Path,
    time::{Duration, Instant},
};

use export::{ExportFormat, JobControl, TimeRange};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [action, source, start, end] = args.as_slice() else {
        panic!("usage: clip trim|mp4|gif <video> <start> <end>");
    };
    let source = Path::new(source);
    let seconds = |text: &str| Duration::from_secs_f64(text.parse().expect("seconds"));
    let editor = export::clip_editor().expect("editing is not available on this platform");
    let info = editor.inspect(source).expect("inspect");
    let range = TimeRange::within(seconds(start), seconds(end), info.length).expect("range");
    let control = JobControl::new(|progress| {
        eprint!("\rattempt {} at {} % ", progress.attempt, progress.percent);
    });

    let started_at = Instant::now();
    let result = match action.as_str() {
        "trim" => editor.trim(source, range, &control),
        "mp4" => editor.export(source, range, ExportFormat::Mp4, &control),
        "gif" => editor.export(source, range, ExportFormat::Gif, &control),
        other => panic!("unknown action {other}"),
    };
    let elapsed = started_at.elapsed();
    match result {
        Ok(clip) => println!(
            "{} holds {:?} to {:?}, made in {elapsed:.1?}",
            clip.path.display(),
            clip.range.start,
            clip.range.end
        ),
        Err(error) => println!("{error} ({elapsed:.1?})"),
    }
}
