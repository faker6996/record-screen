export type RecorderStatus = 'idle' | 'recording' | 'paused' | 'finalizing'

export interface RecorderSnapshot {
  status: RecorderStatus
  elapsedLabel: string
  activeTarget: string
  activeOutputPath: string | null
  activeEncoderLabel: string | null
  canPause: boolean
  pauseNote: string | null
  qualityPreset: string
  outputDirectory: string
  micEnabled: boolean
}

export interface MicCheckSnapshot {
  active: boolean
  level: number
  hasSignal: boolean
  supported: boolean
  error: string | null
}

export interface AppSettings {
  outputDirectory: string
  screenshotDirectory: string
  qualityPreset: string
  micEnabled: boolean
  systemAudioEnabled: boolean
  audioInputId: string
  launchOnLogin: boolean
  showHudDuringRecording: boolean
  captureTargetId: string
  regionX: number
  regionY: number
  regionWidth: number
  regionHeight: number
  regionSourceCaptureTargetId: string
  regionSourceOriginX: number
  regionSourceOriginY: number
  regionSourceScaleFactorMilli: number
  /** The first-run dialog was answered. */
  welcomeCompleted: boolean
  /** The user has decided about the Print key. */
  printKeyOffered: boolean
}

export interface CaptureTargetOption {
  id: string
  label: string
  description: string
}

export interface AudioInputOption {
  id: string
  label: string
  description: string
  kind: 'default' | 'microphone' | 'system'
}

export interface SessionSummary {
  id: string
  title: string
  startedAt: string
  durationLabel: string
  location: string
  sizeLabel: string
}

export interface PermissionCheck {
  name: string
  status: 'granted' | 'pending' | 'unsupported'
  guidance: string
}

export interface RuntimeDiagnostics {
  summary: string
  backendPath: string
  audioBackendPath: string
  encoderBackendPath: string
  readiness: string
  captureSelectionNote: string
  audioSelectionNote: string
  encoderSelectionNote: string
  preferredAudioInputId: string | null
  preferredAudioInputLabel: string | null
  preferredSystemAudioId: string | null
  preferredSystemAudioLabel: string | null
  preferredEncoderLabel: string | null
  supportsCustomRegion: boolean
  /** A region is selected across all monitors instead of inside one of them. */
  regionSpansDisplays: boolean
  customRegionNote: string
  supportsSystemAudio: boolean
  systemAudioNote: string
}

export type ShortcutAction =
  | 'toggleRecording'
  | 'pauseRecording'
  | 'openLauncher'
  | 'toggleMicrophone'
  | 'takeScreenshot'

export interface ShortcutBinding {
  action: ShortcutAction
  label: string
  accelerator: string
  enabled: boolean
  description: string
}

/** A shortcut the system refused, usually because another program owns the keys. */
export interface ShortcutIssue {
  action: ShortcutAction
  message: string
}

/** Who the Print key belongs to, and whether the app may change that. */
export interface PrintKeyStatus {
  state: 'unused' | 'ready' | 'available' | 'manual'
  /** The desktop runs Record Screen for Print, which can be undone. */
  canGiveBack: boolean
  /** Taking Print makes the desktop ask whether the app may take screenshots. */
  asksPermission: boolean
  /** What a system shortcut has to run. */
  command: string
}

export interface BootstrapSnapshot {
  appName: string
  appVersion: string
  appAuthor: string
  appLicense: string
  platform: string
  launcherWindowLabel: string
  recorder: RecorderSnapshot
  settings: AppSettings
  captureTargets: CaptureTargetOption[]
  audioInputs: AudioInputOption[]
  qualityPresets: string[]
  shortcuts: ShortcutBinding[]
  permissions: PermissionCheck[]
  diagnostics: RuntimeDiagnostics
  recentSessions: SessionSummary[]
  roadmap: string[]
}
