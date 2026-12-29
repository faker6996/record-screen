import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type ScreenshotSaveMode = 'quick' | 'dialog'

/** Smaller regions cannot be recorded. The backend checks the same limit. */
export const MIN_RECORDING_SIDE = 64

/** A part of the frozen frame, in its pixels. */
export interface FrameRegion {
  x: number
  y: number
  width: number
  height: number
}

/** The sound a recording started from the overlay will have. */
export interface RecordingChoices {
  micEnabled: boolean
  systemAudioEnabled: boolean
  supportsSystemAudio: boolean
}

/** What the web preview did with the selection. Read by the Playwright specs. */
export interface ScreenshotMockResult {
  action: 'copy' | 'save' | 'cancel' | 'record'
  region?: FrameRegion
  choices?: RecordingChoices | null
  saveMode?: ScreenshotSaveMode
  png?: Blob
}

declare global {
  interface Window {
    __RECORD_SCREEN_SCREENSHOT_RESULT__?: ScreenshotMockResult
    /** Set to true in a spec to simulate dismissing the save dialog. */
    __RECORD_SCREEN_SCREENSHOT_DISMISS_SAVE__?: boolean
    /** Null in a spec simulates a session in which a region cannot be recorded. */
    __RECORD_SCREEN_SCREENSHOT_RECORDING__?: RecordingChoices | null
  }
}

function isTauriRuntime() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

const RECORD_REQUESTED_EVENT = 'screenshot://record-requested'

let mockChoices: RecordingChoices | null = {
  micEnabled: true,
  systemAudioEnabled: false,
  supportsSystemAudio: true,
}

/** A deterministic 1280×720 frame: 40px checkerboard cells with position-dependent colors. */
function mockFrame(): ImageData {
  const canvas = document.createElement('canvas')
  canvas.width = 1280
  canvas.height = 720
  const context = canvas.getContext('2d')
  if (!context) {
    throw new Error('Canvas 2D is unavailable.')
  }
  for (let y = 0; y < canvas.height; y += 40) {
    for (let x = 0; x < canvas.width; x += 40) {
      const isLight = (x / 40 + y / 40) % 2 === 0
      context.fillStyle = `rgb(${Math.round(x / 8)}, ${Math.round(y / 4)}, ${isLight ? 220 : 90})`
      context.fillRect(x, y, 40, 40)
    }
  }
  return context.getImageData(0, 0, canvas.width, canvas.height)
}

const FRAME_HEADER_BYTES = 8

/** Width and height as little-endian u32, then RGBA pixels. See `frame_for` in screenshot.rs. */
function parseFrame(message: ArrayBuffer): ImageData {
  const header = new DataView(message, 0, FRAME_HEADER_BYTES)
  return new ImageData(
    new Uint8ClampedArray(message, FRAME_HEADER_BYTES),
    header.getUint32(0, true),
    header.getUint32(4, true),
  )
}

export const screenshotClient = {
  /** Hides the launcher, freezes the screen and opens the overlays. */
  async start(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('start_screenshot')
    }
  },

  /** The frozen image of this overlay's monitor, in physical pixels. */
  async getFrame(): Promise<ImageData> {
    if (!isTauriRuntime()) {
      return mockFrame()
    }
    return parseFrame(await invoke<ArrayBuffer>('get_screenshot_frame'))
  },

  /** Reveals the overlay window. Call it once the frozen frame is drawn. */
  async ready(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('show_screenshot_overlay')
    }
  },

  /** Copies the image and closes the session. */
  async copy(png: Blob): Promise<void> {
    if (!isTauriRuntime()) {
      window.__RECORD_SCREEN_SCREENSHOT_RESULT__ = { action: 'copy', png }
      return
    }
    await invoke('copy_screenshot', new Uint8Array(await png.arrayBuffer()))
  },

  /** Returns the saved path, or null when the dialog was dismissed and the session stays open. */
  async save(png: Blob, saveMode: ScreenshotSaveMode): Promise<string | null> {
    if (!isTauriRuntime()) {
      if (saveMode === 'dialog' && window.__RECORD_SCREEN_SCREENSHOT_DISMISS_SAVE__) {
        return null
      }
      window.__RECORD_SCREEN_SCREENSHOT_RESULT__ = { action: 'save', saveMode, png }
      return '~/Pictures/Record Screen/screenshot-preview.png'
    }
    return invoke<string | null>(
      'save_screenshot',
      new Uint8Array(await png.arrayBuffer()),
      { headers: { 'x-save-mode': saveMode } },
    )
  },

  /** Null when a region cannot be recorded now, for example during a recording. */
  async getRecordingChoices(): Promise<RecordingChoices | null> {
    if (!isTauriRuntime()) {
      const preset = window.__RECORD_SCREEN_SCREENSHOT_RECORDING__
      if (preset !== undefined) {
        mockChoices = preset
      }
      return mockChoices
    }
    return invoke<RecordingChoices | null>('get_screenshot_recording_choices')
  },

  /** Both sound settings are the ones of the launcher and stay changed. Returns the new value. */
  async toggleMicrophone(): Promise<boolean> {
    if (!isTauriRuntime()) {
      const micEnabled = !mockChoices?.micEnabled
      mockChoices = mockChoices && { ...mockChoices, micEnabled }
      return micEnabled
    }
    return (await invoke<{ micEnabled: boolean }>('toggle_microphone')).micEnabled
  },

  async setSystemAudio(systemAudioEnabled: boolean): Promise<boolean> {
    if (!isTauriRuntime()) {
      mockChoices = mockChoices && { ...mockChoices, systemAudioEnabled }
      return systemAudioEnabled
    }
    const settings = await invoke<{ systemAudioEnabled: boolean }>(
      'update_system_audio_enabled',
      { systemAudioEnabled },
    )
    return settings.systemAudioEnabled
  },

  /** Closes the session and records the region live. */
  async record(region: FrameRegion): Promise<void> {
    if (!isTauriRuntime()) {
      window.__RECORD_SCREEN_SCREENSHOT_RESULT__ = {
        action: 'record',
        region,
        choices: mockChoices,
      }
      return
    }
    await invoke('record_screenshot_region', { region })
  },

  /** The recording shortcut was pressed while the overlay is open. */
  async onRecordRequested(listener: () => void): Promise<() => void> {
    if (!isTauriRuntime()) {
      const handler = () => listener() // Each subscription needs its own function to remove.
      window.addEventListener(RECORD_REQUESTED_EVENT, handler)
      return () => window.removeEventListener(RECORD_REQUESTED_EVENT, handler)
    }
    return listen(RECORD_REQUESTED_EVENT, () => listener())
  },

  async cancel(): Promise<void> {
    if (!isTauriRuntime()) {
      window.__RECORD_SCREEN_SCREENSHOT_RESULT__ = { action: 'cancel' }
      return
    }
    await invoke('cancel_screenshot')
  },
}
