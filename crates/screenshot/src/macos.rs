use crate::{MonitorArea, ScreenshotError, capture_error};

fn region(area: &MonitorArea) -> Result<String, ScreenshotError> {
    let scale = area.scale_factor;
    if !scale.is_finite() || scale <= 0. {
        return Err(capture_error("invalid monitor scale"));
    }
    let points = |v: f64| {
        let n = (v / scale).round();
        if n < f64::from(i32::MIN) || n > f64::from(i32::MAX) {
            return Err(capture_error("monitor coordinate out of range"));
        }
        Ok(n as i32)
    };
    let x = points(area.x.into())?;
    let y = points(area.y.into())?;
    let w = points(area.width.into())?.max(1);
    let h = points(area.height.into())?.max(1);
    Ok(format!("{x},{y},{w},{h}"))
}

#[cfg(target_os = "macos")]
pub(super) fn capture(area: &MonitorArea) -> Result<crate::Frame, ScreenshotError> {
    use std::{
        fs,
        os::unix::fs::DirBuilderExt,
        process::Command,
        sync::atomic::{AtomicU64, Ordering},
    };
    static ID: AtomicU64 = AtomicU64::new(0);
    let rect = region(area)?;
    let dir = loop {
        let name = format!(
            "screenshot-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        );
        let dir = std::env::temp_dir().join(name);
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(capture_error(e)),
        }
    };
    let path = dir.join("capture.png");
    let status = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-t", "png", "-R", &rect])
        .arg(&path)
        .status();
    let image = crate::read_temporary_png(&path);
    let _ = fs::remove_dir_all(&dir);
    let status = status.map_err(capture_error)?;
    if !status.success() || matches!(image, Err(ScreenshotError::Capture(_))) {
        return Err(capture_error(
            "screencapture failed or produced no file. Check Screen Recording permission.",
        ));
    }
    let mut frame = image?;
    for alpha in frame.rgba.iter_mut().skip(3).step_by(4) {
        *alpha = 255;
    }
    Ok(frame)
}

#[test]
fn points() {
    let area = MonitorArea {
        x: -200,
        y: 40,
        width: 200,
        height: 100,
        scale_factor: 2.,
    };
    assert_eq!(region(&area).unwrap(), "-100,20,100,50");
    assert!(
        region(&MonitorArea {
            scale_factor: f64::NAN,
            ..area
        })
        .is_err()
    );
}
