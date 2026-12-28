import { invoke } from '@tauri-apps/api/core'

export type ScreenshotSaveMode = 'quick' | 'dialog'

/** What the web preview did with the exported image. Read by the Playwright specs. */
export interface ScreenshotMockResult {
  action: 'copy' | 'save' | 'cancel'
  saveMode?: ScreenshotSaveMode
  png?: Blob
}

declare global {
  interface Window {
    __RECORD_SCREEN_SCREENSHOT_RESULT__?: ScreenshotMockResult
    /** Set to true in a spec to simulate dismissing the save dialog. */
    __RECORD_SCREEN_SCREENSHOT_DISMISS_SAVE__?: boolean
  }
}

function isTauriRuntime() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

/** A deterministic 1280×720 frame: 40px checkerboard cells with position-dependent colors. */
async function mockFrame(): Promise<Blob> {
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
  return new Promise((resolve, reject) => {
    canvas.toBlob(
      (blob) => (blob ? resolve(blob) : reject(new Error('Unable to encode the mock frame.'))),
      'image/png',
    )
  })
}

export const screenshotClient = {
  /** Hides the launcher, freezes the screen and opens the overlays. */
  async start(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('start_screenshot')
    }
  },

  /** The frozen image of this overlay's monitor, in physical pixels. */
  async getFrame(): Promise<Blob> {
    if (!isTauriRuntime()) {
      return mockFrame()
    }
    const bytes = await invoke<ArrayBuffer>('get_screenshot_frame')
    return new Blob([bytes], { type: 'image/png' })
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

  async cancel(): Promise<void> {
    if (!isTauriRuntime()) {
      window.__RECORD_SCREEN_SCREENSHOT_RESULT__ = { action: 'cancel' }
      return
    }
    await invoke('cancel_screenshot')
  },
}
