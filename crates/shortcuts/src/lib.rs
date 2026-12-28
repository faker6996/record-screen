use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutAction {
    ToggleRecording,
    PauseRecording,
    OpenLauncher,
    ToggleMicrophone,
    TakeScreenshot,
}

impl ShortcutAction {
    pub const ALL: [Self; 5] = [
        Self::ToggleRecording,
        Self::PauseRecording,
        Self::OpenLauncher,
        Self::ToggleMicrophone,
        Self::TakeScreenshot,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ToggleRecording => "Start / stop recording",
            Self::PauseRecording => "Pause / resume recording",
            Self::OpenLauncher => "Open launcher",
            Self::ToggleMicrophone => "Mute / unmute microphone",
            Self::TakeScreenshot => "Take screenshot",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::ToggleRecording => "Instantly begin or finalize the current recording session.",
            Self::PauseRecording => "Freeze capture without losing the current session.",
            Self::OpenLauncher => "Bring the command launcher back into focus from anywhere.",
            Self::ToggleMicrophone => "Mute or unmute the microphone before a recording starts.",
            Self::TakeScreenshot => {
                "Freeze the screen, drag a region, then annotate, copy, or save it."
            }
        }
    }

    pub fn default_accelerator(self) -> &'static str {
        match self {
            Self::ToggleRecording => "CmdOrCtrl+Shift+R",
            Self::PauseRecording => "CmdOrCtrl+Shift+P",
            Self::OpenLauncher => "CmdOrCtrl+Shift+L",
            Self::ToggleMicrophone => "CmdOrCtrl+Shift+M",
            // Most Mac keyboards have no Print key, and Windows 11 opens its Snipping Tool with it.
            Self::TakeScreenshot if cfg!(any(target_os = "macos", target_os = "windows")) => {
                "CmdOrCtrl+Shift+2"
            }
            Self::TakeScreenshot => "Print",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutBinding {
    pub action: ShortcutAction,
    pub label: String,
    pub accelerator: String,
    pub enabled: bool,
    pub description: String,
}

pub fn default_shortcuts() -> Vec<ShortcutBinding> {
    ShortcutAction::ALL
        .into_iter()
        .map(|action| ShortcutBinding {
            action,
            label: action.label().to_string(),
            accelerator: action.default_accelerator().to_string(),
            enabled: true,
            description: action.description().to_string(),
        })
        .collect()
}
