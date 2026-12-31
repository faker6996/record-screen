//! Points the desktop's own Print shortcut at Record Screen, and gives it back.
//!
//! Desktops hold Print for their screenshot tool, so the app cannot register it. Changing the
//! desktop's shortcut works, and it also starts the app when it is not running yet.

use serde::Serialize;
use shortcuts::ShortcutAction;
use tauri::{AppHandle, Manager};

use crate::{AppState, persist_settings, screenshot, with_core};

const EXECUTABLE_NAME: &str = "record-screen-desktop";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PrintKeyState {
    /// Screenshots use another key, so Print is of no interest.
    Unused,
    /// Pressing Print takes a screenshot with Record Screen.
    Ready,
    /// Print belongs to the desktop, which lets the app change that.
    Available,
    /// Print belongs to a program that only the user can take it from.
    Manual,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrintKeyStatus {
    pub state: PrintKeyState,
    /// The desktop runs Record Screen for Print, which can be undone.
    pub can_give_back: bool,
    /// Taking Print makes the desktop ask whether the app may take screenshots.
    pub asks_permission: bool,
    /// What a system shortcut has to run.
    pub command: String,
}

#[cfg(target_os = "linux")]
fn is_our_command(command: &str) -> bool {
    command.contains(EXECUTABLE_NAME) && command.contains(screenshot::CLI_FLAG)
}

fn our_command() -> String {
    let executable = std::env::current_exe().ok().filter(|path| {
        path != std::path::Path::new("/usr/bin")
            .join(EXECUTABLE_NAME)
            .as_path()
    });
    match executable {
        Some(path) => format!("\"{}\" {}", path.display(), screenshot::CLI_FLAG),
        None => format!("{EXECUTABLE_NAME} {}", screenshot::CLI_FLAG),
    }
}

pub(crate) fn status(app: &AppHandle) -> Result<PrintKeyStatus, String> {
    let is_used = with_core(app, |core| core.shortcuts())?
        .iter()
        .any(|binding| {
            binding.action == ShortcutAction::TakeScreenshot
                && binding.enabled
                && binding.accelerator.eq_ignore_ascii_case("print")
        });
    let is_taken = app
        .state::<AppState>()
        .shortcut_issues
        .lock()
        .map_err(|_| "failed to lock shortcut issues".to_string())?
        .iter()
        .any(|issue| issue.action == ShortcutAction::TakeScreenshot);
    let desktop = desktop::current();
    let runs_us = desktop.is_some_and(desktop::Desktop::runs_us);
    let is_taken = is_taken
        || desktop::ignores_global_shortcuts()
        || desktop.is_some_and(desktop::Desktop::holds_print_unnoticed);

    let state = if !is_used {
        PrintKeyState::Unused
    } else if runs_us || !is_taken {
        PrintKeyState::Ready
    } else if desktop.is_some_and(desktop::Desktop::can_be_taken) {
        PrintKeyState::Available
    } else {
        PrintKeyState::Manual
    };
    Ok(PrintKeyStatus {
        state,
        can_give_back: runs_us,
        asks_permission: desktop::ignores_global_shortcuts(),
        command: our_command(),
    })
}

pub(crate) fn take(app: &AppHandle) -> Result<PrintKeyStatus, String> {
    let desktop = desktop::current().ok_or(UNSUPPORTED)?;
    if !desktop.runs_us() {
        if desktop::ignores_global_shortcuts() {
            // Without the permission, Print would lose a tool that works to one that does not.
            screenshot::request_access(app).map_err(|error| {
                crate::runtime_log::log_runtime_error(&format!("Print was not taken | {error}"));
                NOT_ALLOWED.to_string()
            })?;
        }
        let previous = desktop.take(&our_command())?;
        with_core(app, |core| core.update_previous_print_command(previous))?;
        persist_settings(app)?;
        crate::runtime_log::log_runtime_info("the desktop now runs Record Screen for Print");
    }
    status(app)
}

/// Makes the desktop listen for Print again when it is already set to run Record Screen.
///
/// Version 0.1.46 saved the shortcut in an order that GNOME ignores until the next login. The
/// setting outlives an update and even a reinstall, so it looks right while Print does nothing.
pub(crate) fn refresh_in_background() {
    std::thread::spawn(|| {
        let Some(desktop) = desktop::current().filter(|desktop| desktop.runs_us()) else {
            return;
        };
        if let Err(error) = desktop.refresh() {
            crate::runtime_log::log_runtime_error(&format!("Print was not refreshed | {error}"));
        }
    });
}

pub(crate) fn give_back(app: &AppHandle) -> Result<PrintKeyStatus, String> {
    let desktop = desktop::current().ok_or(UNSUPPORTED)?;
    if desktop.runs_us() {
        let previous = with_core(app, |core| core.settings().previous_print_command)?;
        desktop.give_back(previous.as_deref())?;
        with_core(app, |core| core.update_previous_print_command(None))?;
        persist_settings(app)?;
        crate::runtime_log::log_runtime_info("gave Print back to the desktop");
    }
    status(app)
}

const NOT_ALLOWED: &str = "Print still opens your desktop’s tool, because Record Screen may not take \
     screenshots yet. Try again and choose Allow or Share. If nothing asks you, allow it in the \
     system settings under Apps → Record Screen.";
const UNSUPPORTED: &str = "This desktop does not let apps change the Print shortcut.";

#[cfg(not(target_os = "linux"))]
mod desktop {
    #[derive(Clone, Copy)]
    pub(super) enum Desktop {}

    impl Desktop {
        pub(super) fn runs_us(self) -> bool {
            match self {}
        }

        pub(super) fn holds_print_unnoticed(self) -> bool {
            match self {}
        }

        pub(super) fn can_be_taken(self) -> bool {
            match self {}
        }

        pub(super) fn take(self, _command: &str) -> Result<Option<String>, String> {
            match self {}
        }

        pub(super) fn refresh(self) -> Result<(), String> {
            match self {}
        }

        pub(super) fn give_back(self, _previous: Option<&str>) -> Result<(), String> {
            match self {}
        }
    }

    pub(super) fn current() -> Option<Desktop> {
        None
    }

    pub(super) fn ignores_global_shortcuts() -> bool {
        false
    }
}

#[cfg(target_os = "linux")]
mod desktop {
    use std::{env, process::Command};

    use super::is_our_command;

    const XFCE_CHANNEL: &str = "xfce4-keyboard-shortcuts";
    const XFCE_PRINT: &str = "/commands/custom/Print";
    const XFCE_DEFAULT_PRINT: &str = "/commands/default/Print";

    const GNOME_SHELL_KEYS: &str = "org.gnome.shell.keybindings";
    const GNOME_SHELL_PRINT: &str = "show-screenshot-ui";
    const GNOME_CUSTOM_KEYS: &str = "org.gnome.settings-daemon.plugins.media-keys";
    const GNOME_CUSTOM_LIST: &str = "custom-keybindings";
    const GNOME_CUSTOM_KEY: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
    const GNOME_OUR_PATH: &str =
        "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/record-screen/";

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Desktop {
        Xfce,
        Gnome,
    }

    /// Wayland delivers a grabbed key only while an X11 window has the focus.
    pub(super) fn ignores_global_shortcuts() -> bool {
        env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty())
    }

    pub(super) fn current() -> Option<Desktop> {
        let desktop = named(&env::var("XDG_CURRENT_DESKTOP").ok()?)?;
        let has_settings = match desktop {
            Desktop::Xfce => run("xfconf-query", &["-c", XFCE_CHANNEL, "-l"]).is_ok(),
            Desktop::Gnome => gnome_get(GNOME_SHELL_KEYS, GNOME_SHELL_PRINT).is_ok(),
        };
        has_settings.then_some(desktop)
    }

    fn named(current_desktop: &str) -> Option<Desktop> {
        current_desktop
            .split(':')
            .find_map(|name| match name.to_ascii_uppercase().as_str() {
                "XFCE" => Some(Desktop::Xfce),
                "GNOME" => Some(Desktop::Gnome),
                _ => None,
            })
    }

    impl Desktop {
        pub(super) fn runs_us(self) -> bool {
            match self {
                Self::Xfce => xfce_get(XFCE_PRINT).is_some_and(|command| is_our_command(&command)),
                Self::Gnome => {
                    gnome_print_owner().is_some_and(|path| path == GNOME_OUR_PATH)
                        && gnome_list(GNOME_SHELL_KEYS, GNOME_SHELL_PRINT)
                            .is_ok_and(|keys| !keys.iter().any(|key| key == "Print"))
                }
            }
        }

        /// GNOME on X11 grabs keys with XInput 2. The X server then lets the app grab them as well
        /// and reports no conflict. Print works while the app runs and opens GNOME's tool otherwise.
        pub(super) fn holds_print_unnoticed(self) -> bool {
            match self {
                Self::Xfce => false,
                Self::Gnome => {
                    gnome_print_owner().is_some()
                        || gnome_list(GNOME_SHELL_KEYS, GNOME_SHELL_PRINT)
                            .is_ok_and(|keys| keys.iter().any(|key| key == "Print"))
                }
            }
        }

        pub(super) fn can_be_taken(self) -> bool {
            match self {
                Self::Xfce => true,
                // The user gave Print to another program. Two bindings would fight over it.
                Self::Gnome => gnome_print_owner().is_none_or(|path| path == GNOME_OUR_PATH),
            }
        }

        /// Returns the command to restore later, when the desktop had one.
        pub(super) fn take(self, command: &str) -> Result<Option<String>, String> {
            match self {
                Self::Xfce => {
                    let previous = xfce_get(XFCE_PRINT);
                    xfce_set(XFCE_PRINT, command)?;
                    Ok(previous)
                }
                Self::Gnome => {
                    // GNOME tries to grab Print for the custom shortcut only once, which fails
                    // until its own shortcut has let go.
                    let keys = gnome_list(GNOME_SHELL_KEYS, GNOME_SHELL_PRINT)?;
                    let others: Vec<String> =
                        keys.iter().filter(|key| *key != "Print").cloned().collect();
                    gnome_set(GNOME_SHELL_KEYS, GNOME_SHELL_PRINT, &format_list(&others))?;
                    if let Err(error) = gnome_add_our_shortcut(command) {
                        let _ = gnome_set(GNOME_SHELL_KEYS, GNOME_SHELL_PRINT, &format_list(&keys));
                        return Err(error);
                    }
                    Ok(None)
                }
            }
        }

        /// GNOME grabs the key of a custom shortcut when the shortcut appears in its list.
        pub(super) fn refresh(self) -> Result<(), String> {
            match self {
                Self::Xfce => Ok(()),
                Self::Gnome => {
                    let paths = gnome_list(GNOME_CUSTOM_KEYS, GNOME_CUSTOM_LIST)?;
                    let others: Vec<String> = paths
                        .iter()
                        .filter(|path| *path != GNOME_OUR_PATH)
                        .cloned()
                        .collect();
                    gnome_set(GNOME_CUSTOM_KEYS, GNOME_CUSTOM_LIST, &format_list(&others))?;
                    gnome_set(GNOME_CUSTOM_KEYS, GNOME_CUSTOM_LIST, &format_list(&paths))
                }
            }
        }

        pub(super) fn give_back(self, previous: Option<&str>) -> Result<(), String> {
            match self {
                Self::Xfce => match previous
                    .map(str::to_string)
                    .or_else(|| xfce_get(XFCE_DEFAULT_PRINT))
                {
                    Some(command) => xfce_set(XFCE_PRINT, &command),
                    None => run(
                        "xfconf-query",
                        &["-c", XFCE_CHANNEL, "-p", XFCE_PRINT, "-r"],
                    )
                    .map(drop),
                },
                Self::Gnome => {
                    let mut paths = gnome_list(GNOME_CUSTOM_KEYS, GNOME_CUSTOM_LIST)?;
                    paths.retain(|path| path != GNOME_OUR_PATH);
                    gnome_set(GNOME_CUSTOM_KEYS, GNOME_CUSTOM_LIST, &format_list(&paths))?;
                    let key = format!("{GNOME_CUSTOM_KEY}:{GNOME_OUR_PATH}");
                    run("gsettings", &["reset-recursively", &key])?;
                    let mut keys = gnome_list(GNOME_SHELL_KEYS, GNOME_SHELL_PRINT)?;
                    if !keys.iter().any(|key| key == "Print") {
                        keys.push("Print".to_string());
                    }
                    gnome_set(GNOME_SHELL_KEYS, GNOME_SHELL_PRINT, &format_list(&keys))
                }
            }
        }
    }

    fn run(program: &str, arguments: &[&str]) -> Result<String, String> {
        let output = Command::new(program)
            .args(arguments)
            .output()
            .map_err(|error| format!("unable to run {program}: {error}"))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("{program} failed: {message}"))
    }

    fn xfce_get(property: &str) -> Option<String> {
        run("xfconf-query", &["-c", XFCE_CHANNEL, "-p", property])
            .ok()
            .filter(|command| !command.is_empty())
    }

    fn xfce_set(property: &str, command: &str) -> Result<(), String> {
        // `-n` creates the property when it is missing and otherwise only sets it.
        let arguments = [
            "-c",
            XFCE_CHANNEL,
            "-p",
            property,
            "-n",
            "-t",
            "string",
            "-s",
            command,
        ];
        run("xfconf-query", &arguments).map(drop)
    }

    fn gnome_get(schema: &str, key: &str) -> Result<String, String> {
        run("gsettings", &["get", schema, key])
    }

    /// `gsettings` parses values, so text must be quoted or its own quotes break it.
    fn quote(text: &str) -> String {
        format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
    }

    fn gnome_set(schema: &str, key: &str, value: &str) -> Result<(), String> {
        run("gsettings", &["set", schema, key, value]).map(drop)
    }

    fn gnome_list(schema: &str, key: &str) -> Result<Vec<String>, String> {
        gnome_get(schema, key).map(|value| parse_list(&value))
    }

    fn gnome_add_our_shortcut(command: &str) -> Result<(), String> {
        let key = format!("{GNOME_CUSTOM_KEY}:{GNOME_OUR_PATH}");
        gnome_set(&key, "name", &quote("Record Screen screenshot"))?;
        gnome_set(&key, "command", &quote(command))?;
        gnome_set(&key, "binding", &quote("Print"))?;
        let mut paths = gnome_list(GNOME_CUSTOM_KEYS, GNOME_CUSTOM_LIST)?;
        if !paths.iter().any(|path| path == GNOME_OUR_PATH) {
            paths.push(GNOME_OUR_PATH.to_string());
            gnome_set(GNOME_CUSTOM_KEYS, GNOME_CUSTOM_LIST, &format_list(&paths))?;
        }
        Ok(())
    }

    /// The custom shortcut that uses Print, if any.
    fn gnome_print_owner() -> Option<String> {
        gnome_list(GNOME_CUSTOM_KEYS, GNOME_CUSTOM_LIST)
            .ok()?
            .into_iter()
            .find(|path| {
                gnome_get(&format!("{GNOME_CUSTOM_KEY}:{path}"), "binding")
                    .is_ok_and(|binding| binding == "'Print'")
            })
    }

    /// Reads `['a', 'b']` or `@as []`. Key names and paths contain no quotes.
    fn parse_list(value: &str) -> Vec<String> {
        value
            .split('\'')
            .skip(1)
            .step_by(2)
            .map(str::to_string)
            .collect()
    }

    fn format_list(items: &[String]) -> String {
        let quoted: Vec<String> = items.iter().map(|item| quote(item)).collect();
        format!("[{}]", quoted.join(", "))
    }

    #[cfg(test)]
    mod tests {
        use super::{Desktop, format_list, named, parse_list, quote};

        #[test]
        fn recognizes_the_desktop_among_several_names() {
            assert_eq!(named("ubuntu:GNOME"), Some(Desktop::Gnome));
            assert_eq!(named("XFCE"), Some(Desktop::Xfce));
            assert_eq!(named("KDE"), None);
            assert_eq!(named("X-Cinnamon"), None);
        }

        #[test]
        fn quotes_text_for_gsettings() {
            assert_eq!(quote(r#""/opt/a b/app" --x"#), r#"'"/opt/a b/app" --x'"#);
            assert_eq!(quote(r"it's \ here"), r"'it\'s \\ here'");
        }

        #[test]
        fn setting_lists_survive_a_round_trip() {
            assert!(parse_list("@as []").is_empty());
            assert_eq!(format_list(&[]), "[]");
            let value = "['Print', '<Shift>Print']";
            assert_eq!(parse_list(value), ["Print", "<Shift>Print"]);
            assert_eq!(format_list(&parse_list(value)), value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_our_command, our_command};

    #[test]
    fn recognizes_its_own_command() {
        assert!(is_our_command("record-screen-desktop --screenshot"));
        assert!(is_our_command(
            "\"/opt/x/record-screen-desktop\" --screenshot"
        ));
        assert!(!is_our_command("record-screen-desktop"));
        assert!(!is_our_command("xfce4-screenshooter -r -c"));
        assert!(our_command().ends_with(" --screenshot"));
    }
}
