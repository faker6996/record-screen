//! One window across every monitor, so a selection can cross from one screen to the next.
//!
//! Only on X11 for now. Elsewhere the callers fall back to one monitor at a time.

use screenshot::MonitorArea;
use tauri::AppHandle;

/// WebKit refuses canvases beyond this many pixels per side.
const MAX_SIDE: u32 = 16_384;

pub(crate) struct DesktopSpan {
    pub(crate) bounds: MonitorArea,
    pub(crate) monitors: Vec<MonitorArea>,
}

impl DesktopSpan {
    /// The monitors in CSS pixels relative to the spanning window, the one at `x`, `y` first.
    pub(crate) fn displays_from(&self, x: f64, y: f64) -> serde_json::Value {
        let scale = self.bounds.scale_factor.max(1.0);
        let mut monitors = self.monitors.clone();
        if let Some(index) = area_index_at(&monitors, x, y) {
            monitors.swap(0, index);
        }
        monitors
            .iter()
            .map(|monitor| {
                serde_json::json!({
                    "x": f64::from(monitor.x - self.bounds.x) / scale,
                    "y": f64::from(monitor.y - self.bounds.y) / scale,
                    "width": f64::from(monitor.width) / scale,
                    "height": f64::from(monitor.height) / scale,
                })
            })
            .collect()
    }
}

pub(crate) fn monitor_areas(app: &AppHandle) -> tauri::Result<Vec<MonitorArea>> {
    Ok(distinct_areas(app.available_monitors()?.iter().map(
        |monitor| MonitorArea {
            x: monitor.position().x,
            y: monitor.position().y,
            width: monitor.size().width,
            height: monitor.size().height,
            scale_factor: monitor.scale_factor(),
        },
    )))
}

/// The whole desktop, or `None` when a single window cannot or need not cover it.
pub(crate) fn of(monitors: &[MonitorArea]) -> Option<DesktopSpan> {
    let bounds = bounding_area(monitors)?;
    is_supported().then(|| DesktopSpan {
        bounds,
        monitors: monitors.to_vec(),
    })
}

/// Different scale factors have no common pixel grid to select on.
fn bounding_area(monitors: &[MonitorArea]) -> Option<MonitorArea> {
    let [first, _, ..] = monitors else {
        return None;
    };
    if monitors
        .iter()
        .any(|monitor| monitor.scale_factor != first.scale_factor)
    {
        return None;
    }

    let left = monitors.iter().map(|area| area.x).min()?;
    let top = monitors.iter().map(|area| area.y).min()?;
    let right = monitors
        .iter()
        .map(|area| area.x + area.width as i32)
        .max()?;
    let bottom = monitors
        .iter()
        .map(|area| area.y + area.height as i32)
        .max()?;
    let (width, height) = ((right - left) as u32, (bottom - top) as u32);
    (width <= MAX_SIDE && height <= MAX_SIDE).then_some(MonitorArea {
        x: left,
        y: top,
        width,
        height,
        scale_factor: first.scale_factor,
    })
}

/// Mirrored monitors report the same bounds and count once.
fn distinct_areas(areas: impl Iterator<Item = MonitorArea>) -> Vec<MonitorArea> {
    let mut distinct: Vec<MonitorArea> = Vec::new();
    for area in areas.filter(|area| area.width > 0 && area.height > 0) {
        if !distinct.contains(&area) {
            distinct.push(area);
        }
    }
    distinct
}

pub(crate) fn area_index_at(areas: &[MonitorArea], x: f64, y: f64) -> Option<usize> {
    areas.iter().position(|area| {
        let (left, top) = (f64::from(area.x), f64::from(area.y));
        x >= left
            && x < left + f64::from(area.width)
            && y >= top
            && y < top + f64::from(area.height)
    })
}

/// Whether the window manager can stretch a fullscreen window over several monitors.
#[cfg(target_os = "linux")]
pub(crate) fn is_supported() -> bool {
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ConnectionExt},
    };

    if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty()) {
        return false;
    }
    let query = || -> Result<bool, Box<dyn std::error::Error>> {
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection.setup().roots[screen].root;
        let supported = connection.intern_atom(true, b"_NET_SUPPORTED")?;
        let spanning = connection.intern_atom(true, b"_NET_WM_FULLSCREEN_MONITORS")?;
        let (supported, spanning) = (supported.reply()?.atom, spanning.reply()?.atom);
        if supported == x11rb::NONE || spanning == x11rb::NONE {
            return Ok(false);
        }
        let hints = connection
            .get_property(false, root, supported, AtomEnum::ATOM, 0, 1024)?
            .reply()?;
        Ok(hints
            .value32()
            .is_some_and(|mut atoms| atoms.any(|atom| atom == spanning)))
    };
    query().unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn is_supported() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::{DesktopSpan, area_index_at, bounding_area, distinct_areas};
    use screenshot::MonitorArea;

    fn area(x: i32, y: i32) -> MonitorArea {
        MonitorArea {
            x,
            y,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        }
    }

    #[test]
    fn bounds_cover_monitors_at_different_heights() {
        let bounds = bounding_area(&[area(0, 200), area(-1920, 0)]).expect("two monitors span");
        assert_eq!(
            (bounds.x, bounds.y, bounds.width, bounds.height),
            (-1920, 0, 3840, 1280)
        );
    }

    #[test]
    fn one_monitor_or_mixed_scale_factors_do_not_span() {
        assert!(bounding_area(&[area(0, 0)]).is_none());
        let scaled = MonitorArea {
            scale_factor: 2.0,
            ..area(1920, 0)
        };
        assert!(bounding_area(&[area(0, 0), scaled]).is_none());
        assert!(bounding_area(&[area(0, 0), area(20_000, 0)]).is_none());
    }

    #[test]
    fn displays_are_relative_and_start_with_the_active_one() {
        let monitors = vec![area(-1920, 0), area(0, 200)];
        let span = DesktopSpan {
            bounds: bounding_area(&monitors).unwrap(),
            monitors,
        };
        let displays = span.displays_from(10.0, 300.0);
        assert_eq!(displays[0]["x"], 1920.0);
        assert_eq!(displays[0]["y"], 200.0);
        assert_eq!(displays[1]["x"], 0.0);
    }

    #[test]
    fn mirrored_monitors_count_once() {
        let areas = distinct_areas([area(0, 0), area(0, 0), area(1920, 0)].into_iter());
        assert_eq!(areas, vec![area(0, 0), area(1920, 0)]);
    }

    #[test]
    fn finds_the_monitor_under_the_cursor() {
        let areas = [area(0, 0), area(-1920, 0)];
        assert_eq!(area_index_at(&areas, 10.0, 10.0), Some(0));
        assert_eq!(area_index_at(&areas, -1.0, 10.0), Some(1));
        assert_eq!(area_index_at(&areas, 1920.0, 10.0), None);
    }
}
