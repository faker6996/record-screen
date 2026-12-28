#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires DISPLAY with WAYLAND_DISPLAY unset"]
fn x11_capture() {
    use screenshot::{MonitorArea, capture_monitors};
    assert!(std::env::var_os("DISPLAY").is_some_and(|s| !s.is_empty()));
    assert!(std::env::var_os("WAYLAND_DISPLAY").is_none_or(|s| s.is_empty()));
    let area = MonitorArea {
        x: -1,
        y: -1,
        width: 65,
        height: 65,
        scale_factor: 1.,
    };
    let frames = capture_monitors(&[
        area,
        MonitorArea {
            x: 0,
            y: 0,
            width: 64,
            height: 64,
            ..area
        },
    ])
    .unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].rgba.len(), 65 * 65 * 4);
    assert_eq!(&frames[0].rgba[..4], &[0, 0, 0, 255]);
    assert_eq!(frames[1].rgba.len(), 64 * 64 * 4);
    for frame in frames {
        assert!(frame.rgba.chunks_exact(4).all(|p| p[3] == 255));
    }
}

#[test]
#[ignore = "overwrites the system clipboard"]
fn clipboard_round_trip() {
    use screenshot::{Frame, copy_to_clipboard};
    let frame = Frame {
        width: 2,
        height: 1,
        rgba: vec![1, 2, 3, 255, 4, 5, 6, 255],
    };
    copy_to_clipboard(frame.clone()).unwrap();
    let image = arboard::Clipboard::new().unwrap().get_image().unwrap();
    assert_eq!((image.width, image.height), (2, 1));
    assert_eq!(image.bytes.as_ref(), frame.rgba);
}
