export type AppSurface =
  | 'main'
  | 'hud'
  | 'region-selector'
  | 'target-preview'
  | 'screenshot'

/** A monitor in CSS pixels, relative to a window that covers several of them. */
export interface DisplayRect {
  x: number
  y: number
  width: number
  height: number
}

export interface RegionSelectorSurfaceContext {
  originX: number
  originY: number
  width: number
  height: number
  scaleFactor: number
  captureTargetId: string
  /** The active monitor first; empty when the window covers one monitor. */
  displays?: DisplayRect[]
  initialRegion?: {
    left: number
    top: number
    width: number
    height: number
  }
}

export interface TargetPreviewSurfaceContext {
  title: string
  detail?: string
  sequence: number
  style: 'badge' | 'region-outline'
}

export type AppPlatform = 'linux' | 'macos' | 'windows'

declare global {
  interface Window {
    __RECORD_SCREEN_PLATFORM__?: AppPlatform
    __RECORD_SCREEN_SURFACE__?: AppSurface
    /** Set when the screenshot overlay covers several monitors, the active one first. */
    __RECORD_SCREEN_DISPLAYS__?: DisplayRect[]
    __RECORD_SCREEN_SELECTOR_CONTEXT__?: RegionSelectorSurfaceContext
    __RECORD_SCREEN_TARGET_PREVIEW_CONTEXT__?: TargetPreviewSurfaceContext
  }
}

export function getAppSurface(): AppSurface {
  if (typeof window === 'undefined') {
    return 'main'
  }

  if (window.__RECORD_SCREEN_SURFACE__ === 'hud') {
    return 'hud'
  }

  if (window.__RECORD_SCREEN_SURFACE__ === 'region-selector') {
    return 'region-selector'
  }

  if (window.__RECORD_SCREEN_SURFACE__ === 'target-preview') {
    return 'target-preview'
  }

  if (window.__RECORD_SCREEN_SURFACE__ === 'screenshot') {
    return 'screenshot'
  }

  return 'main'
}

export function getAppPlatform(): AppPlatform | null {
  if (typeof window === 'undefined') {
    return null
  }

  return window.__RECORD_SCREEN_PLATFORM__ ?? null
}
