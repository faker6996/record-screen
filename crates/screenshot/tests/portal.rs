#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires dbus-run-session"]
fn early_portal_response() {
    use screenshot::{Frame, MonitorArea, ScreenshotError, capture_monitors, encode_png};
    use std::collections::HashMap;
    use zbus::{
        blocking::{Connection, MessageIterator},
        zvariant::{ObjectPath, OwnedValue, Value},
    };
    // Keep the mock service off the user's session bus.
    if std::env::var_os("SCREENSHOT_PRIVATE_BUS").is_none() {
        let status = std::process::Command::new("dbus-run-session")
            .arg("--")
            .arg(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "early_portal_response"])
            .env("SCREENSHOT_PRIVATE_BUS", "1")
            .env("WAYLAND_DISPLAY", "mock")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let path = std::env::current_dir()
        .unwrap()
        .join(format!("portal test {}.png", std::process::id()));
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let frame = Frame {
        width: 1,
        height: 1,
        rgba: vec![10, 20, 30, 255],
    };
    let bus = Connection::session().unwrap();
    bus.request_name("org.freedesktop.portal.Desktop").unwrap();
    let mut messages = MessageIterator::from(&bus);
    std::fs::File::create_new(&path).unwrap();
    std::fs::write(&path, encode_png(&frame).unwrap()).unwrap();
    let server = std::thread::spawn(move || {
        for status in [0u32, 1] {
            let msg = messages
                .find_map(|msg| {
                    let msg = msg.unwrap();
                    (msg.header()
                        .member()
                        .is_some_and(|m| m.as_str() == "Screenshot"))
                    .then_some(msg)
                })
                .unwrap();
            let (_, mut options): (String, HashMap<String, OwnedValue>) =
                msg.body().deserialize().unwrap();
            assert!(!bool::try_from(options.remove("interactive").unwrap()).unwrap());
            let token = String::try_from(options.remove("handle_token").unwrap()).unwrap();
            let header = msg.header();
            let sender = header.sender().unwrap();
            let id = sender.as_str()[1..].replace('.', "_");
            let handle = format!("/org/freedesktop/portal/desktop/request/{id}/{token}");
            let results = HashMap::from([("uri", Value::from(uri.as_str()))]);
            bus.emit_signal(
                Some(sender.as_str()),
                handle.as_str(),
                "org.freedesktop.portal.Request",
                "Response",
                &(status, results),
            )
            .unwrap();
            bus.reply(&header, &ObjectPath::try_from(handle.as_str()).unwrap())
                .unwrap();
        }
    });
    let areas = [MonitorArea {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
        scale_factor: 1.,
    }];
    assert_eq!(capture_monitors(&areas).unwrap(), [frame]);
    assert!(!path.exists());
    assert!(matches!(
        capture_monitors(&areas),
        Err(ScreenshotError::Cancelled)
    ));
    server.join().unwrap();
}
