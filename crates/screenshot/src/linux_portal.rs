use crate::{Frame, MonitorArea, ScreenshotError, capture_error, read_temporary_png};
use std::{collections::HashMap, path::PathBuf, sync::mpsc, time::Duration};
use url::Url;
use zbus::{
    blocking::{Connection, Proxy, connection::Builder},
    zvariant::{OwnedObjectPath, OwnedValue, Value},
};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const TIMEOUT: Duration = Duration::from_secs(60);
/// The name of the installed desktop file, which the bundler takes from `productName`.
const APP_ID: &str = "Record Screen";

/// Tells the portal which app is asking. It would otherwise guess from the way the process was
/// started, and a permission given to the app menu's launch would not count for the Print key's.
fn register(conn: &Connection) {
    let options: HashMap<&str, Value> = HashMap::new();
    // Older portals have no registry, and a build that is not installed has no desktop file.
    let _ = conn.call_method(
        Some(PORTAL),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.host.portal.Registry"),
        "Register",
        &(APP_ID, options),
    );
}

fn request(conn: &Connection) -> Result<String, ScreenshotError> {
    register(conn);
    let sender = conn
        .unique_name()
        .ok_or_else(|| capture_error("missing D-Bus unique name"))?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");
    // Each request has a dedicated connection, so its sender makes the path unique.
    let token = "screenshot";
    let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    let request = Proxy::new(
        conn,
        PORTAL,
        path.as_str(),
        "org.freedesktop.portal.Request",
    )
    .map_err(capture_error)?;
    let mut signals = request.receive_signal("Response").map_err(capture_error)?;
    let options = HashMap::from([
        ("interactive", Value::from(false)),
        ("handle_token", Value::from(token)),
    ]);
    let portal = Proxy::new(
        conn,
        PORTAL,
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot",
    )
    .map_err(capture_error)?;
    let handle: OwnedObjectPath = portal
        .call("Screenshot", &("", options))
        .map_err(capture_error)?;
    if handle.as_str() != path {
        return Err(capture_error("unexpected portal request path"));
    }
    let signal = signals
        .next()
        .ok_or_else(|| capture_error("portal disconnected"))?;
    let (status, mut results): (u32, HashMap<String, OwnedValue>) =
        signal.body().deserialize().map_err(capture_error)?;
    match status {
        0 => String::try_from(
            results
                .remove("uri")
                .ok_or_else(|| capture_error("missing screenshot URI"))?,
        )
        .map_err(capture_error),
        1 => Err(ScreenshotError::Cancelled),
        _ => Err(ScreenshotError::Denied),
    }
}

fn local_path(uri: &str) -> Result<PathBuf, ScreenshotError> {
    let url = Url::parse(uri).map_err(capture_error)?;
    if url.scheme() != "file" {
        return Err(capture_error("expected file URI"));
    }
    url.to_file_path()
        .map_err(|_| capture_error("expected local file URI"))
}

pub(super) fn capture(areas: &[MonitorArea]) -> Result<Vec<Frame>, ScreenshotError> {
    let conn = Builder::session()
        .map_err(capture_error)?
        .method_timeout(TIMEOUT)
        .build()
        .map_err(capture_error)?;
    let worker = conn.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .spawn(move || {
            // The caller gave up just as the portal answered: do not leave the picture on disk.
            if let Err(mpsc::SendError(Ok(uri))) = tx.send(request(&worker))
                && let Ok(path) = local_path(&uri)
            {
                let _ = std::fs::remove_file(path);
            }
        })
        .map_err(capture_error)?;
    let uri = rx.recv_timeout(TIMEOUT).map_err(|e| {
        // Method timeouts alone cannot interrupt a blocking signal iterator.
        let _ = conn.close();
        capture_error(format!("waiting for portal response: {e}"))
    })??;
    let frame = read_temporary_png(&local_path(&uri)?)?;
    crop(&frame, areas)
}

/// Cuts the portal picture into monitors. `areas` must list every monitor, because the picture
/// always spans the whole desktop.
///
/// The compositor lays monitors out in logical units and scales the result uniformly, so shares are
/// computed in logical units: with mixed scale factors, physical sizes would misplace the cuts.
fn crop(frame: &Frame, areas: &[MonitorArea]) -> Result<Vec<Frame>, ScreenshotError> {
    let logical: Vec<[f64; 4]> = areas
        .iter()
        .map(|a| {
            let scale = if a.scale_factor > 0. {
                a.scale_factor
            } else {
                1.
            };
            let (x, y) = (f64::from(a.x) / scale, f64::from(a.y) / scale);
            let (width, height) = (f64::from(a.width) / scale, f64::from(a.height) / scale);
            [x, y, x + width, y + height]
        })
        .collect();
    let min = |i: usize| logical.iter().map(|r| r[i]).fold(f64::INFINITY, f64::min);
    let max = |i: usize| {
        logical
            .iter()
            .map(|r| r[i])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let (left, top, right, bottom) = (min(0), min(1), max(2), max(3));
    let map = |pos: f64, extent: f64, pixels: u32| {
        // Float-to-int casts saturate, and the result is clamped to the picture.
        ((pos / extent * f64::from(pixels)).round() as u32).min(pixels)
    };
    logical
        .iter()
        .map(|r| {
            let x0 = map(r[0] - left, right - left, frame.width);
            let x1 = map(r[2] - left, right - left, frame.width);
            let y0 = map(r[1] - top, bottom - top, frame.height);
            let y1 = map(r[3] - top, bottom - top, frame.height);
            let (width, height) = (x1 - x0, y1 - y0);
            let len =
                crate::rgba_len(width, height).ok_or_else(|| capture_error("empty portal crop"))?;
            let mut rgba = Vec::with_capacity(len);
            for row in y0..y1 {
                let start = ((row * frame.width + x0) * 4) as usize;
                rgba.extend_from_slice(&frame.rgba[start..start + width as usize * 4]);
            }
            for alpha in rgba.iter_mut().skip(3).step_by(4) {
                *alpha = 255;
            }
            Ok(Frame {
                width,
                height,
                rgba,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scaled_negative_origin() {
        let frame = Frame {
            width: 3,
            height: 2,
            rgba: (0..6).flat_map(|v| [v, 0, 0, 0]).collect(),
        };
        let area = MonitorArea {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
            scale_factor: 2.,
        };
        let frames = crop(
            &frame,
            &[
                area,
                MonitorArea {
                    x: -2,
                    y: -2,
                    height: 4,
                    ..area
                },
            ],
        )
        .unwrap();
        assert_eq!(
            frames[0],
            Frame {
                width: 1,
                height: 1,
                rgba: vec![5, 0, 0, 255]
            }
        );
        assert_eq!(
            frames[1].rgba,
            [0, 0, 0, 255, 1, 0, 0, 255, 3, 0, 0, 255, 4, 0, 0, 255]
        );
    }

    #[test]
    fn mixed_scale_factors_use_the_logical_layout() {
        // 2x monitor (2 logical px wide) left of a 1x monitor (4 logical px wide).
        let frame = Frame {
            width: 6,
            height: 1,
            rgba: (0..6).flat_map(|v| [v, 0, 0, 255]).collect(),
        };
        let left = MonitorArea {
            x: 0,
            y: 0,
            width: 4,
            height: 2,
            scale_factor: 2.,
        };
        let right = MonitorArea {
            x: 2,
            width: 4,
            height: 1,
            scale_factor: 1.,
            ..left
        };
        let frames = crop(&frame, &[left, right]).unwrap();
        assert_eq!((frames[0].width, frames[1].width), (2, 4));
        assert_eq!(frames[1].rgba[0], 2);
    }
}
