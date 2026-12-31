import { listen } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/core'
import type { BugReportDraft, BugReportForm } from '../types/bug-report'
import type {
  ClipDetails,
  ClipFormat,
  ClipProgress,
  ClipRange,
  SavedClip,
} from '../types/clips'
import type {
  AudioInputOption,
  AppSettings,
  BootstrapSnapshot,
  CaptureTargetOption,
  MicCheckSnapshot,
  PermissionCheck,
  PrintKeyStatus,
  RecorderSnapshot,
  RuntimeDiagnostics,
  SessionSummary,
  ShortcutBinding,
  ShortcutIssue,
} from '../types/desktop'

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown
    /** Web preview only: starts as a new user with this Print key. */
    __RECORD_SCREEN_MOCK_PRINT_KEY__?: PrintKeyStatus
    /** An older version finished the first-run dialog without offering the Print key. */
    __RECORD_SCREEN_MOCK_UPDATED__?: boolean
    /** Web preview only: the version that GitHub offers. */
    __RECORD_SCREEN_MOCK_LATEST_VERSION__?: string
    /** Web preview only: recordings with a microphone fail with this error. */
    __RECORD_SCREEN_MOCK_MICROPHONE_ERROR__?: string
    /** Web preview only: the report that was copied last. Read by the Playwright specs. */
    __RECORD_SCREEN_COPIED_BUG_REPORT__?: BugReportDraft
    /** Web preview only: true simulates a system on which videos cannot be edited. */
    __RECORD_SCREEN_MOCK_NO_CLIP_EDITOR__?: boolean
    __RECORD_SCREEN_MOCK_EXPORT_ERROR__?: string
  }
}

const LATEST_RELEASE_URL =
  'https://api.github.com/repos/faker6996/record-screen/releases/latest'
/** A release starts without the installers that take longer to build. */
const INSTALLER_SUFFIXES: Partial<Record<string, string>> = {
  linux: '.deb',
  macos: '.dmg',
  windows: '-setup.exe',
}

interface GitHubRelease {
  tag_name: string
  assets: Array<{ name: string }>
}

const mockSnapshot: BootstrapSnapshot = {
  appName: 'Record Screen',
  appVersion: '0.1.46',
  appAuthor: 'Tran Van Bach',
  appLicense: 'MIT',
  platform: 'web-preview',
  launcherWindowLabel: 'main',
  recorder: {
    status: 'idle',
    elapsedLabel: 'Ready when you are',
    activeTarget: 'Full desktop',
    activeOutputPath: null,
    activeEncoderLabel: null,
    canPause: true,
    pauseNote: null,
    qualityPreset: '1080p / 30 fps',
    outputDirectory: '~/Movies/Record Screen',
    micEnabled: true,
  },
  settings: {
    outputDirectory: '~/Movies/Record Screen',
    screenshotDirectory: '~/Pictures/Record Screen',
    qualityPreset: '1080p / 30 fps',
    micEnabled: true,
    systemAudioEnabled: false,
    audioInputId: 'default',
    launchOnLogin: false,
    showHudDuringRecording: true,
    captureTargetId: 'full-desktop',
    regionX: 160,
    regionY: 120,
    regionWidth: 1280,
    regionHeight: 720,
    regionSourceCaptureTargetId: 'full-desktop',
    regionSourceOriginX: 0,
    regionSourceOriginY: 0,
    regionSourceScaleFactorMilli: 1000,
    welcomeCompleted: true,
    printKeyOffered: true,
  },
  captureTargets: [
    {
      id: 'full-desktop',
      label: 'Full desktop',
      description: 'Record the entire active desktop layout.',
    },
    {
      id: 'monitor:display-1',
      label: 'Display 1',
      description: 'Record only the primary display.',
    },
    {
      id: 'monitor:display-2',
      label: 'Display 2',
      description: 'Record only the secondary display.',
    },
    {
      id: 'window:terminal',
      label: 'Window · Terminal',
      description: '960 x 540 at 80, 80',
    },
    {
      id: 'window:browser',
      label: 'Window · Quarterly report – Firefox',
      description: '1280 x 800 at 200, 120',
    },
    {
      id: 'region:custom',
      label: 'Custom region',
      description: 'Capture a reusable region at 160, 120 with size 1280 x 720.',
    },
  ],
  audioInputs: [
    {
      id: 'default',
      label: 'Default input',
      description: 'Use the system default microphone.',
      kind: 'default',
    },
    {
      id: 'built-in-mic',
      label: 'Built-in Microphone',
      description: 'MacBook Pro Microphone Array',
      kind: 'microphone',
    },
    {
      id: 'usb-audio',
      label: 'USB Audio Interface',
      description: 'External microphone over USB.',
      kind: 'microphone',
    },
    {
      id: 'system-loopback',
      label: 'System audio · Built-in Output',
      description: 'Loopback monitor source for desktop audio.',
      kind: 'system',
    },
  ],
  qualityPresets: [
    '720p / 30 fps',
    '1080p / 30 fps',
    '1080p / 60 fps',
    '1440p / 60 fps',
    '4K / 60 fps',
  ],
  shortcuts: [
    {
      action: 'toggleRecording',
      label: 'Start / stop recording',
      accelerator: 'CmdOrCtrl+Shift+R',
      enabled: true,
      description: 'Instantly begin or finalize the current recording session.',
    },
    {
      action: 'pauseRecording',
      label: 'Pause / resume recording',
      accelerator: 'CmdOrCtrl+Shift+P',
      enabled: true,
      description: 'Freeze capture without losing the current session.',
    },
    {
      action: 'openLauncher',
      label: 'Open launcher',
      accelerator: 'CmdOrCtrl+Shift+L',
      enabled: true,
      description: 'Bring the command launcher back into focus from anywhere.',
    },
    {
      action: 'toggleMicrophone',
      label: 'Mute / unmute microphone',
      accelerator: 'CmdOrCtrl+Shift+M',
      enabled: true,
      description: 'Mute or unmute the microphone before a recording starts.',
    },
    {
      action: 'takeScreenshot',
      label: 'Take screenshot',
      accelerator: 'Print',
      enabled: true,
      description: 'Freeze the screen, drag a region, then annotate, copy, or save it.',
    },
  ],
  permissions: [
    {
      name: 'Launcher readiness',
      status: 'granted',
      guidance: 'The shell and keyboard controls are available in preview mode.',
    },
    {
      name: 'Screen recording',
      status: 'pending',
      guidance: 'Native permission probing will activate when the Tauri shell is running.',
    },
  ],
  diagnostics: {
    summary: 'Preview runtime',
    backendPath: 'Mock desktop client',
    audioBackendPath: 'Mock audio backend',
    encoderBackendPath: 'Mock encoder backend',
    readiness: 'Web preview uses mocked launcher state and does not start a native recorder.',
    captureSelectionNote: 'Capture selected the first available backend in the registry.',
    audioSelectionNote: 'Audio selected the first available backend in the registry.',
    encoderSelectionNote: 'Encoder selected the first available backend in the registry.',
    preferredAudioInputId: 'preview-mic-id',
    preferredAudioInputLabel: 'Preview microphone',
    preferredSystemAudioId: 'preview-speakers-id',
    preferredSystemAudioLabel: 'Preview speakers',
    preferredEncoderLabel: 'Preview H.264 encoder',
    supportsCustomRegion: true,
    regionSpansDisplays: false,
    customRegionNote: 'Preview mode can show the custom-region flow.',
    supportsSystemAudio: true,
    systemAudioNote: 'Preview mode exposes a mock system-audio loopback source.',
  },
  recentSessions: [
    {
      id: 'preview-1',
      title: 'Product walkthrough',
      startedAt: 'Mar 12, 2026 · 20:30',
      durationLabel: '14 min',
      location: '~/Movies/Record Screen/product-walkthrough.mp4',
      sizeLabel: '426 MB',
    },
    {
      id: 'preview-2',
      title: 'Bug repro clip',
      startedAt: 'Mar 11, 2026 · 17:05',
      durationLabel: '5 min',
      location: '~/Movies/Record Screen/bug-repro.mov',
      sizeLabel: '118 MB',
    },
  ],
  roadmap: [
    'Launcher shell and global shortcuts',
    'Permission-aware recording bootstrap',
    'Cross-platform capture backends',
    'Review and export workflow',
  ],
}

let mockMicCheckState: MicCheckSnapshot = {
  active: false,
  level: 0,
  hasSignal: false,
  supported: true,
  error: null,
}

let mockMicCheckTimer: number | null = null
let mockRecordingFinalizeTimer: number | null = null
let mockRecordingStartTimer: number | null = null
let mockRecordingElapsedTimer: number | null = null
let mockRecordingElapsedSeconds = 0
const mockRecorderListeners = new Set<(snapshot: RecorderSnapshot) => void>()

function emitMockRecorderState() {
  const snapshot = structuredClone(mockSnapshot.recorder)
  for (const listener of mockRecorderListeners) {
    listener(snapshot)
  }
}

function clearMockRecordingTimers() {
  if (mockRecordingStartTimer !== null) {
    window.clearTimeout(mockRecordingStartTimer)
    mockRecordingStartTimer = null
  }

  if (mockRecordingFinalizeTimer !== null) {
    window.clearTimeout(mockRecordingFinalizeTimer)
    mockRecordingFinalizeTimer = null
  }

  if (mockRecordingElapsedTimer !== null) {
    window.clearInterval(mockRecordingElapsedTimer)
    mockRecordingElapsedTimer = null
  }
}

function formatMockElapsedLabel(totalSeconds: number) {
  const hours = Math.floor(totalSeconds / 3600)
  const minutes = Math.floor((totalSeconds % 3600) / 60)
  const seconds = totalSeconds % 60

  return [hours, minutes, seconds]
    .map((value) => value.toString().padStart(2, '0'))
    .join(':')
}

function resetMockRecorderToIdle() {
  clearMockRecordingTimers()
  mockRecordingElapsedSeconds = 0
  mockSnapshot.recorder = {
    ...mockSnapshot.recorder,
    status: 'idle',
    elapsedLabel: 'Ready when you are',
    activeOutputPath: null,
    activeEncoderLabel: null,
    canPause: true,
    pauseNote: null,
  }
}

function startMockElapsedTimer() {
  if (mockRecordingElapsedTimer !== null) {
    return
  }

  mockRecordingElapsedTimer = window.setInterval(() => {
    if (mockSnapshot.recorder.status !== 'recording') {
      return
    }

    mockRecordingElapsedSeconds += 1
    mockSnapshot.recorder.elapsedLabel = formatMockElapsedLabel(
      mockRecordingElapsedSeconds,
    )
    emitMockRecorderState()
  }, 1000)
}

function scheduleMockRecordingStart() {
  clearMockRecordingTimers()
  mockRecordingStartTimer = window.setTimeout(() => {
    mockRecordingStartTimer = null
    if (mockSnapshot.recorder.status !== 'recording') {
      return
    }

    mockSnapshot.recorder.activeEncoderLabel = 'preview-h264'
    mockSnapshot.recorder.canPause = true
    mockSnapshot.recorder.pauseNote = null
    emitMockRecorderState()
    startMockElapsedTimer()
  }, 1500)
}

function scheduleMockRecordingFinalize() {
  if (mockRecordingFinalizeTimer !== null) {
    return
  }

  mockRecordingFinalizeTimer = window.setTimeout(() => {
    mockRecordingFinalizeTimer = null
    resetMockRecorderToIdle()
    emitMockRecorderState()
  }, 900)
}

function stopMockMicCheck() {
  if (mockMicCheckTimer !== null) {
    window.clearInterval(mockMicCheckTimer)
    mockMicCheckTimer = null
  }
  mockMicCheckState = {
    active: false,
    level: 0,
    hasSignal: false,
    supported: true,
    error: null,
  }
}

const MOCK_CLIP_LENGTH_MS = 60_000
const MOCK_CLIP_JOB_MS = 600
let cancelMockClipJob: (() => void) | null = null

/** Adds the copy to Recent like the app does, and resolves to null when it is cancelled. */
function mockSaveClip(
  recordingPath: string,
  suffix: string,
  range: ClipRange,
  failure?: string,
) {
  return new Promise<SavedClip | null>((resolve, reject) => {
    const timer = window.setTimeout(() => {
      cancelMockClipJob = null
      if (failure) {
        reject(new Error(failure))
        return
      }
      const copyPath = recordingPath.replace(/\.\w+$/, suffix)
      const source = mockSnapshot.recentSessions.find((item) => item.location === recordingPath)
      if (source && !suffix.endsWith('.gif')) {
        mockSnapshot.recentSessions.unshift({ ...source, id: copyPath, location: copyPath })
      }
      mockRecentListeners.forEach((listener) => listener())
      resolve({ recordingPath: copyPath, ...range })
    }, MOCK_CLIP_JOB_MS)
    cancelMockClipJob = () => {
      window.clearTimeout(timer)
      cancelMockClipJob = null
      resolve(null)
    }
  })
}

const mockProgressListeners = new Set<(progress: ClipProgress) => void>()
const mockRecentListeners = new Set<() => void>()
const mockBugReportDrafts = new Map<string, BugReportDraft>()

/** The first recording has saved details; the second is from before they were kept. */
function mockBugReport(recordingPath: string): BugReportForm {
  const hasDetails = recordingPath === mockSnapshot.recentSessions[0]?.location
  return {
    draft: mockBugReportDrafts.get(recordingPath) ?? {
      title: '',
      steps: [],
      expected: '',
      actual: '',
      app: '',
      os: hasDetails ? 'Ubuntu 26.04 LTS (X11)' : '',
      display: hasDetails ? '1920 × 1080 at 100%' : '',
    },
    recorded: hasDetails ? 'window' : null,
    recorderVersion: hasDetails ? mockSnapshot.appVersion : null,
  }
}

function mockPrintKey(): PrintKeyStatus {
  return (
    window.__RECORD_SCREEN_MOCK_PRINT_KEY__ ?? {
      state: 'ready',
      canGiveBack: false,
      asksPermission: false,
      command: 'record-screen-desktop --screenshot',
    }
  )
}

function isTauriRuntime() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

async function command<T>(
  name: string,
  args?: Record<string, unknown>,
): Promise<T> {
  if (!isTauriRuntime()) {
    switch (name) {
      case 'get_bootstrap':
        return structuredClone({
          ...mockSnapshot,
          settings: {
            ...mockSnapshot.settings,
            welcomeCompleted:
              mockSnapshot.settings.welcomeCompleted &&
              (!window.__RECORD_SCREEN_MOCK_PRINT_KEY__ ||
                window.__RECORD_SCREEN_MOCK_UPDATED__ === true),
            printKeyOffered:
              mockSnapshot.settings.printKeyOffered && !window.__RECORD_SCREEN_MOCK_PRINT_KEY__,
          },
        }) as T
      case 'get_recorder_snapshot':
        return structuredClone(mockSnapshot.recorder) as T
      case 'get_capture_targets':
        return structuredClone(mockSnapshot.captureTargets) as T
      case 'get_audio_inputs':
        return structuredClone(mockSnapshot.audioInputs) as T
      case 'toggle_recording':
        if (mockSnapshot.recorder.status === 'idle') {
          if (mockSnapshot.recorder.micEnabled && window.__RECORD_SCREEN_MOCK_MICROPHONE_ERROR__) {
            throw window.__RECORD_SCREEN_MOCK_MICROPHONE_ERROR__
          }
          clearMockRecordingTimers()
          mockRecordingElapsedSeconds = 0
          mockSnapshot.recorder.status = 'recording'
          mockSnapshot.recorder.activeOutputPath =
            '~/Movies/Record Screen/recording-preview.mp4'
          mockSnapshot.recorder.activeEncoderLabel = null
          mockSnapshot.recorder.elapsedLabel = '00:00:00'
          mockSnapshot.recorder.canPause = false
          mockSnapshot.recorder.pauseNote =
            'Recorder is still preparing the native capture session.'
          emitMockRecorderState()
          scheduleMockRecordingStart()
          return structuredClone(mockSnapshot.recorder) as T
        }
        if (
          mockSnapshot.recorder.status === 'recording' ||
          mockSnapshot.recorder.status === 'paused'
        ) {
          clearMockRecordingTimers()
          mockSnapshot.recorder.status = 'finalizing'
          mockSnapshot.recorder.canPause = false
          mockSnapshot.recorder.pauseNote =
            'Recording is finalizing the output file. Pause is unavailable right now.'
          mockSnapshot.recorder.elapsedLabel = `Finalizing ${formatMockElapsedLabel(
            mockRecordingElapsedSeconds,
          )}`
          emitMockRecorderState()
          scheduleMockRecordingFinalize()
        }
        return structuredClone(mockSnapshot.recorder) as T
      case 'pause_resume':
        if (mockSnapshot.recorder.status === 'recording') {
          clearMockRecordingTimers()
          mockSnapshot.recorder.status = 'paused'
          mockSnapshot.recorder.elapsedLabel = `Paused at ${formatMockElapsedLabel(
            mockRecordingElapsedSeconds,
          )}`
          emitMockRecorderState()
          return structuredClone(mockSnapshot.recorder) as T
        }
        if (mockSnapshot.recorder.status === 'paused') {
          mockSnapshot.recorder.status = 'recording'
          mockSnapshot.recorder.elapsedLabel = formatMockElapsedLabel(
            mockRecordingElapsedSeconds,
          )
          emitMockRecorderState()
          startMockElapsedTimer()
          return structuredClone(mockSnapshot.recorder) as T
        }
        return null as T
      case 'toggle_microphone':
        mockSnapshot.recorder.micEnabled = !mockSnapshot.recorder.micEnabled
        mockSnapshot.settings.micEnabled = mockSnapshot.recorder.micEnabled
        emitMockRecorderState()
        return structuredClone(mockSnapshot.recorder) as T
      case 'start_mic_check':
        stopMockMicCheck()
        mockMicCheckState = {
          active: true,
          level: 0.14,
          hasSignal: true,
          supported: true,
          error: null,
        }
        return structuredClone(mockMicCheckState) as T
      case 'stop_mic_check':
        stopMockMicCheck()
        return structuredClone(mockMicCheckState) as T
      case 'update_quality_preset': {
        const qualityPreset = String(args?.qualityPreset ?? '')
        if (mockSnapshot.qualityPresets.includes(qualityPreset)) {
          mockSnapshot.settings.qualityPreset = qualityPreset
          mockSnapshot.recorder.qualityPreset = qualityPreset
        }
        return structuredClone(mockSnapshot.settings) as T
      }
      case 'update_launch_on_login':
        mockSnapshot.settings.launchOnLogin = Boolean(args?.launchOnLogin)
        return structuredClone(mockSnapshot.settings) as T
      case 'update_system_audio_enabled':
        mockSnapshot.settings.systemAudioEnabled = Boolean(args?.systemAudioEnabled)
        return structuredClone(mockSnapshot.settings) as T
      case 'update_show_hud_during_recording':
        mockSnapshot.settings.showHudDuringRecording = Boolean(
          args?.showHudDuringRecording,
        )
        return structuredClone(mockSnapshot.settings) as T
      case 'update_capture_target': {
        const captureTargetId = String(args?.captureTargetId ?? '')
        const captureTarget = mockSnapshot.captureTargets.find(
          (target) => target.id === captureTargetId,
        )
        if (captureTarget) {
          mockSnapshot.settings.captureTargetId = captureTarget.id
          mockSnapshot.recorder.activeTarget = captureTarget.label
        }
        return structuredClone(mockSnapshot.settings) as T
      }
      case 'update_region_source_capture_target': {
        const regionSourceCaptureTargetId = String(
          args?.regionSourceCaptureTargetId ?? '',
        )
        if (regionSourceCaptureTargetId) {
          mockSnapshot.settings.captureTargetId = 'region:custom'
          mockSnapshot.settings.regionSourceCaptureTargetId =
            regionSourceCaptureTargetId
          mockSnapshot.recorder.activeTarget = 'Custom region'
        }
        return structuredClone(mockSnapshot.settings) as T
      }
      case 'update_audio_input': {
        const audioInputId = String(args?.audioInputId ?? '')
        const audioInput = mockSnapshot.audioInputs.find(
          (input) => input.id === audioInputId,
        )
        if (audioInput) {
          mockSnapshot.settings.audioInputId = audioInput.id
        }
        return structuredClone(mockSnapshot.settings) as T
      }
      case 'update_output_directory': {
        const outputDirectory = String(args?.outputDirectory ?? '').trim()
        if (outputDirectory) {
          mockSnapshot.settings.outputDirectory = outputDirectory
          mockSnapshot.recorder.outputDirectory = outputDirectory
        }
        return structuredClone(mockSnapshot.settings) as T
      }
      case 'update_custom_region': {
        mockSnapshot.settings.regionX = Number(args?.regionX ?? mockSnapshot.settings.regionX)
        mockSnapshot.settings.regionY = Number(args?.regionY ?? mockSnapshot.settings.regionY)
        mockSnapshot.settings.regionWidth = Number(
          args?.regionWidth ?? mockSnapshot.settings.regionWidth,
        )
        mockSnapshot.settings.regionHeight = Number(
          args?.regionHeight ?? mockSnapshot.settings.regionHeight,
        )
        if (typeof args?.regionSourceCaptureTargetId === 'string') {
          mockSnapshot.settings.regionSourceCaptureTargetId = String(
            args.regionSourceCaptureTargetId,
          )
        }
        mockSnapshot.settings.captureTargetId = 'region:custom'
        const customRegionTarget = mockSnapshot.captureTargets.find(
          (target) => target.id === 'region:custom',
        )
        if (customRegionTarget) {
          customRegionTarget.description = `Capture a reusable region at ${mockSnapshot.settings.regionX}, ${mockSnapshot.settings.regionY} with size ${mockSnapshot.settings.regionWidth} x ${mockSnapshot.settings.regionHeight}.`
        }
        return structuredClone(mockSnapshot.settings) as T
      }
      case 'pick_output_directory':
      case 'pick_screenshot_directory':
        return structuredClone(mockSnapshot.settings) as T
      case 'get_shortcut_issues':
        return [] as T
      case 'get_print_key_status':
        return structuredClone(mockPrintKey()) as T
      case 'take_print_key':
        window.__RECORD_SCREEN_MOCK_PRINT_KEY__ = {
          ...mockPrintKey(),
          state: 'ready',
          canGiveBack: true,
        }
        return structuredClone(mockPrintKey()) as T
      case 'give_back_print_key':
        window.__RECORD_SCREEN_MOCK_PRINT_KEY__ = {
          ...mockPrintKey(),
          state: 'available',
          canGiveBack: false,
        }
        return structuredClone(mockPrintKey()) as T
      case 'complete_welcome':
        mockSnapshot.settings.welcomeCompleted = true
        mockSnapshot.settings.printKeyOffered = true
        return structuredClone(mockSnapshot.settings) as T
      case 'reset_shortcuts':
        mockSnapshot.shortcuts = structuredClone(mockSnapshot.shortcuts.map((shortcut) => ({
          ...shortcut,
          accelerator:
            shortcut.action === 'toggleRecording'
              ? 'CmdOrCtrl+Shift+R'
              : shortcut.action === 'pauseRecording'
                ? 'CmdOrCtrl+Shift+P'
                : shortcut.action === 'openLauncher'
                  ? 'CmdOrCtrl+Shift+L'
                  : shortcut.action === 'takeScreenshot'
                    ? 'Print'
                    : 'CmdOrCtrl+Shift+M',
        })))
        return structuredClone(mockSnapshot.shortcuts) as T
      case 'update_shortcut': {
        const action = String(args?.action ?? '') as ShortcutBinding['action']
        const accelerator = String(args?.accelerator ?? '').trim()
        if (!accelerator) {
          throw new Error('Shortcut accelerator is empty.')
        }
        const existingShortcut = mockSnapshot.shortcuts.find(
          (shortcut) => shortcut.action !== action && shortcut.accelerator === accelerator,
        )
        if (existingShortcut) {
          throw new Error(
            `shortcut conflict: \`${accelerator}\` is already assigned to ${existingShortcut.label}.`,
          )
        }
        mockSnapshot.shortcuts = mockSnapshot.shortcuts.map((shortcut) =>
          shortcut.action === action
            ? { ...shortcut, accelerator }
            : shortcut,
        )
        return structuredClone(mockSnapshot.shortcuts) as T
      }
      case 'focus_launcher':
      case 'show_hud':
      case 'show_custom_region_preview':
      case 'show_region_selector':
      case 'hide_hud':
      case 'hide_region_selector':
      case 'hide_target_preview':
      case 'open_recording':
      case 'reveal_recording_in_folder':
      case 'open_permission_settings':
      case 'open_release_page':
        return undefined as T
      case 'get_clip_details':
        return (
          window.__RECORD_SCREEN_MOCK_NO_CLIP_EDITOR__
            ? null
            : {
                lengthMs: MOCK_CLIP_LENGTH_MS,
                keyFramesMs: Array.from({ length: 30 }, (_, index) => index * 2_000),
                hasAudio: true,
                formats: ['mp4', 'gif'],
              }
        ) as T
      case 'trim_recording': {
        const startMs = Number(args?.startMs)
        return (await mockSaveClip(String(args?.recordingPath), '-trimmed.mp4', {
          startMs: startMs - (startMs % 2_000),
          endMs: Number(args?.endMs),
        })) as T
      }
      case 'export_recording':
        mockProgressListeners.forEach((listener) => listener({ percent: 40, attempt: 2 }))
        return (await mockSaveClip(
          String(args?.recordingPath),
          `-small.${String(args?.format)}`,
          { startMs: Number(args?.startMs), endMs: Number(args?.endMs) },
          window.__RECORD_SCREEN_MOCK_EXPORT_ERROR__,
        )) as T
      case 'cancel_clip_job':
        cancelMockClipJob?.()
        return undefined as T
      case 'get_bug_report':
        return structuredClone(mockBugReport(String(args?.recordingPath))) as T
      case 'save_bug_report_draft':
        mockBugReportDrafts.set(
          String(args?.recordingPath),
          structuredClone(args?.draft as BugReportDraft),
        )
        return undefined as T
      case 'copy_bug_report':
        window.__RECORD_SCREEN_COPIED_BUG_REPORT__ = structuredClone(args?.draft as BugReportDraft)
        return undefined as T
      case 'get_recording_preview_url':
        return '' as T
      case 'save_recording_copy':
        return `~/Downloads/${String(args?.recordingPath ?? '').split(/[\\/]/).filter(Boolean).at(-1) ?? 'recording.mp4'}` as T
      case 'trash_recordings': {
        const recordingPaths = Array.isArray(args?.recordingPaths)
          ? args.recordingPaths.map((value) => String(value))
          : []
        mockSnapshot.recentSessions = mockSnapshot.recentSessions.filter(
          (session) => !recordingPaths.includes(session.location),
        )
        return structuredClone(mockSnapshot.recentSessions) as T
      }
      case 'get_permissions':
        return structuredClone(mockSnapshot.permissions) as T
      case 'get_recent_recordings':
        return structuredClone(mockSnapshot.recentSessions) as T
      case 'request_permission': {
        const permissionName = String(args?.permissionName ?? '')
        mockSnapshot.permissions = mockSnapshot.permissions.map((permission) =>
          permission.name === permissionName
            ? { ...permission, status: 'granted' }
            : permission,
        )
        return structuredClone(mockSnapshot.permissions) as T
      }
      default:
        throw new Error(`Unsupported preview command: ${name}`)
    }
  }

  try {
    return await invoke<T>(name, args)
  } catch (error) {
    throw new Error(extractCommandErrorMessage(error, name))
  }
}

function extractCommandErrorMessage(error: unknown, commandName: string): string {
  if (typeof error === 'string' && error.trim()) {
    return error
  }

  if (error instanceof Error && error.message.trim()) {
    return error.message
  }

  if (error && typeof error === 'object') {
    const record = error as Record<string, unknown>

    const directMessage = firstString([
      record.message,
      record.error,
      record.details,
      record.reason,
    ])
    if (directMessage) {
      return directMessage
    }

    const cause = record.cause
    if (cause && typeof cause === 'object') {
      const causeMessage = firstString([
        (cause as Record<string, unknown>).message,
        (cause as Record<string, unknown>).error,
      ])
      if (causeMessage) {
        return causeMessage
      }
    }
  }

  return `Command \`${commandName}\` failed.`
}

function firstString(values: unknown[]): string | null {
  for (const value of values) {
    if (typeof value === 'string' && value.trim()) {
      return value
    }
  }

  return null
}

export const desktopClient = {
  getBootstrap() {
    return command<BootstrapSnapshot>('get_bootstrap')
  },
  getRuntimeDiagnostics() {
    return command<RuntimeDiagnostics>('get_runtime_diagnostics')
  },
  getRecorderSnapshot() {
    return command<RecorderSnapshot>('get_recorder_snapshot')
  },
  getCaptureTargets() {
    return command<CaptureTargetOption[]>('get_capture_targets')
  },
  getAudioInputs() {
    return command<AudioInputOption[]>('get_audio_inputs')
  },
  focusLauncher() {
    return command<void>('focus_launcher')
  },
  showHud() {
    return command<void>('show_hud')
  },
  showCustomRegionPreview() {
    return command<void>('show_custom_region_preview')
  },
  showRegionSelector() {
    return command<void>('show_region_selector')
  },
  hideHud() {
    return command<void>('hide_hud')
  },
  hideTargetPreview() {
    return command<void>('hide_target_preview')
  },
  hideRegionSelector() {
    return command<void>('hide_region_selector')
  },
  startHudDrag() {
    return command<void>('start_hud_drag')
  },
  toggleRecording() {
    return command<RecorderSnapshot>('toggle_recording')
  },
  pauseResume() {
    return command<RecorderSnapshot | null>('pause_resume')
  },
  startMicCheck() {
    return command<MicCheckSnapshot>('start_mic_check')
  },
  stopMicCheck() {
    return command<MicCheckSnapshot>('stop_mic_check')
  },
  toggleMicrophone() {
    return command<RecorderSnapshot>('toggle_microphone')
  },
  resetShortcuts() {
    return command<ShortcutBinding[]>('reset_shortcuts')
  },
  updateShortcut(action: ShortcutBinding['action'], accelerator: string) {
    return command<ShortcutBinding[]>('update_shortcut', {
      action,
      accelerator,
    })
  },
  updateQualityPreset(qualityPreset: string) {
    return command<AppSettings>('update_quality_preset', { qualityPreset })
  },
  updateLaunchOnLogin(launchOnLogin: boolean) {
    return command<AppSettings>('update_launch_on_login', { launchOnLogin })
  },
  updateSystemAudioEnabled(systemAudioEnabled: boolean) {
    return command<AppSettings>('update_system_audio_enabled', {
      systemAudioEnabled,
    })
  },
  updateShowHudDuringRecording(showHudDuringRecording: boolean) {
    return command<AppSettings>('update_show_hud_during_recording', {
      showHudDuringRecording,
    })
  },
  updateCaptureTarget(captureTargetId: string, captureTargetLabel?: string) {
    return command<AppSettings>('update_capture_target', {
      captureTargetId,
      captureTargetLabel,
    })
  },
  updateRegionSourceCaptureTarget(regionSourceCaptureTargetId: string) {
    return command<AppSettings>('update_region_source_capture_target', {
      regionSourceCaptureTargetId,
    })
  },
  updateAudioInput(audioInputId: string) {
    return command<AppSettings>('update_audio_input', { audioInputId })
  },
  updateOutputDirectory(outputDirectory: string) {
    return command<AppSettings>('update_output_directory', { outputDirectory })
  },
  updateCustomRegion(
    regionX: number,
    regionY: number,
    regionWidth: number,
    regionHeight: number,
    regionSourceCaptureTargetId?: string,
    regionSourceOriginX?: number,
    regionSourceOriginY?: number,
    regionSourceScaleFactorMilli?: number,
  ) {
    return command<AppSettings>('update_custom_region', {
      regionX,
      regionY,
      regionWidth,
      regionHeight,
      regionSourceCaptureTargetId,
      regionSourceOriginX,
      regionSourceOriginY,
      regionSourceScaleFactorMilli,
    })
  },
  pickScreenshotDirectory() {
    return command<AppSettings | null>('pick_screenshot_directory')
  },
  getShortcutIssues() {
    return command<ShortcutIssue[]>('get_shortcut_issues')
  },
  getPrintKeyStatus() {
    return command<PrintKeyStatus>('get_print_key_status')
  },
  takePrintKey() {
    return command<PrintKeyStatus>('take_print_key')
  },
  giveBackPrintKey() {
    return command<PrintKeyStatus>('give_back_print_key')
  },
  completeWelcome() {
    return command<AppSettings>('complete_welcome')
  },
  pickOutputDirectory() {
    return command<AppSettings | null>('pick_output_directory')
  },
  getPermissions() {
    return command<PermissionCheck[]>('get_permissions')
  },
  getRecentRecordings() {
    return command<SessionSummary[]>('get_recent_recordings')
  },
  getRecordingPreviewUrl(recordingPath: string) {
    return command<string>('get_recording_preview_url', { recordingPath })
  },
  /** Null when the video cannot be edited on this computer. */
  getClipDetails(recordingPath: string) {
    return command<ClipDetails | null>('get_clip_details', { recordingPath })
  },
  /** Null when it was cancelled. */
  trimRecording(recordingPath: string, range: ClipRange) {
    return command<SavedClip | null>('trim_recording', { recordingPath, ...range })
  },
  /** Null when it was cancelled. */
  exportRecording(recordingPath: string, range: ClipRange, format: ClipFormat) {
    return command<SavedClip | null>('export_recording', { recordingPath, ...range, format })
  },
  async subscribeClipProgress(listener: (progress: ClipProgress) => void) {
    if (!isTauriRuntime()) {
      mockProgressListeners.add(listener)
      return () => {
        mockProgressListeners.delete(listener)
      }
    }

    return listen<ClipProgress>('library://clip-progress', (event) => {
      listener(event.payload)
    })
  },
  cancelClipJob() {
    return command<void>('cancel_clip_job')
  },
  getBugReport(recordingPath: string) {
    return command<BugReportForm>('get_bug_report', { recordingPath })
  },
  /** Kept while the app runs, also when the launcher is closed. */
  saveBugReportDraft(recordingPath: string, draft: BugReportDraft) {
    return command<void>('save_bug_report_draft', { recordingPath, draft })
  },
  copyBugReport(recordingPath: string, draft: BugReportDraft) {
    return command<void>('copy_bug_report', { recordingPath, draft })
  },
  requestPermission(permissionName: string) {
    return command<PermissionCheck[]>('request_permission', { permissionName })
  },
  /** The newest version with an installer for this platform, or `null`. */
  async getLatestVersion(platform: string) {
    if (!isTauriRuntime()) {
      return window.__RECORD_SCREEN_MOCK_LATEST_VERSION__ ?? null
    }

    const response = await fetch(LATEST_RELEASE_URL)
    if (!response.ok) {
      throw new Error(`GitHub answered ${response.status}`)
    }
    const release = (await response.json()) as GitHubRelease
    const suffix = INSTALLER_SUFFIXES[platform]
    const hasInstaller =
      suffix !== undefined && release.assets.some((asset) => asset.name.endsWith(suffix))
    return hasInstaller ? release.tag_name.replace(/^v/, '') : null
  },
  openReleasePage() {
    return command<void>('open_release_page')
  },
  openPermissionSettings(permissionName: string) {
    return command<void>('open_permission_settings', { permissionName })
  },
  openRecording(recordingPath: string) {
    return command<void>('open_recording', { recordingPath })
  },
  revealRecordingInFolder(recordingPath: string) {
    return command<void>('reveal_recording_in_folder', { recordingPath })
  },
  saveRecordingCopy(recordingPath: string) {
    return command<string | null>('save_recording_copy', { recordingPath })
  },
  trashRecordings(recordingPaths: string[]) {
    return command<SessionSummary[]>('trash_recordings', { recordingPaths })
  },
  async subscribeRecorderState(
    listener: (snapshot: RecorderSnapshot) => void,
  ) {
    if (!isTauriRuntime()) {
      listener(structuredClone(mockSnapshot.recorder))
      mockRecorderListeners.add(listener)
      return () => {
        mockRecorderListeners.delete(listener)
      }
    }

    const unlisten = await listen<RecorderSnapshot>(
      'recorder://state-changed',
      (event) => {
        listener(event.payload)
      },
    )
    return unlisten
  },
  async subscribeRuntimeError(listener: (message: string) => void) {
    if (!isTauriRuntime()) {
      return () => undefined
    }

    const unlisten = await listen<string>('recorder://runtime-error', (event) => {
      listener(event.payload)
    })
    // The launcher may have been opened because of an error.
    const missedError = await invoke<string | null>('take_missed_error')
    if (missedError) {
      listener(missedError)
    }
    return unlisten
  },
  async subscribeHudShown(listener: () => void) {
    if (!isTauriRuntime()) {
      return () => undefined
    }

    const unlisten = await listen('recorder://hud-shown', () => {
      listener()
    })
    return unlisten
  },
  async subscribeRecentSessionsRefreshRequest(listener: () => void) {
    if (!isTauriRuntime()) {
      mockRecentListeners.add(listener)
      return () => {
        mockRecentListeners.delete(listener)
      }
    }

    const unlisten = await listen('recorder://recent-sessions-refresh-requested', () => {
      listener()
    })
    return unlisten
  },
  async subscribeBootstrapRefreshRequest(listener: () => void) {
    if (!isTauriRuntime()) {
      return () => undefined
    }

    const unlisten = await listen('recorder://bootstrap-refresh-requested', () => {
      listener()
    })
    return unlisten
  },
  async subscribeMicCheckState(listener: (snapshot: MicCheckSnapshot) => void) {
    if (!isTauriRuntime()) {
      listener(structuredClone(mockMicCheckState))
      mockMicCheckTimer = window.setInterval(() => {
        if (!mockMicCheckState.active) {
          return
        }

        const nextLevel = 0.08 + Math.random() * 0.72
        mockMicCheckState = {
          active: true,
          level: nextLevel,
          hasSignal: nextLevel >= 0.1,
          supported: true,
          error: null,
        }
        listener(structuredClone(mockMicCheckState))
      }, 180)

      return () => {
        stopMockMicCheck()
      }
    }

    const unlisten = await listen<MicCheckSnapshot>(
      'recorder://mic-check-state',
      (event) => {
        listener(event.payload)
      },
    )
    return unlisten
  },
}
