// Without this, Windows opens a console next to the app, and closing it ends the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
fn configure_linux_webkit_environment() {
    use std::{env, path::Path};

    let has_nvidia = Path::new("/proc/driver/nvidia/version").exists()
        || Path::new("/sys/module/nvidia").exists();

    if has_nvidia {
        for key in [
            "WEBKIT_DISABLE_DMABUF_RENDERER",
            "WEBKIT_GST_DMABUF_SINK_DISABLED",
            "WEBKIT_GST_DISABLE_GL_SINK",
        ] {
            if env::var_os(key).is_none() {
                // SAFETY: called once at process startup in main() before spawning threads.
                unsafe {
                    env::set_var(key, "1");
                }
            }
        }
    }
}

/// Makes glibc give freed screen frames back to the system. By default it learns from the first
/// 8 MB frame to keep such blocks, and the app grows with every screenshot.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn return_freed_memory() {
    const LIMIT: libc::c_int = 128 * 1024;
    // SAFETY: called in main() before any other thread starts.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, LIMIT);
        libc::mallopt(libc::M_TRIM_THRESHOLD, LIMIT);
        libc::mallopt(libc::M_ARENA_MAX, 2);
    }
}

fn main() {
    #[cfg(target_os = "windows")]
    if std::env::var_os("RS_BEFORE").is_none() {
        capture_windows::keep_com_running();
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    return_freed_memory();
    #[cfg(target_os = "linux")]
    configure_linux_webkit_environment();

    record_screen_desktop_lib::run();
}
