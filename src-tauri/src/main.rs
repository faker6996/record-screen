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

fn main() {
    #[cfg(target_os = "linux")]
    configure_linux_webkit_environment();

    record_screen_desktop_lib::run();
}
