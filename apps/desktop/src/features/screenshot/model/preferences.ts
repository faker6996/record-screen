import {
  ANNOTATION_COLORS,
  DEFAULT_COLOR,
  DEFAULT_STROKE_SIZE,
  STROKE_SIZES,
  type AnnotationColor,
  type StrokeSize,
} from './types'

const STORAGE_KEY = 'record-screen:screenshot-prefs'

export interface ScreenshotPreferences {
  color: AnnotationColor
  strokeSize: StrokeSize
}

function isValidColor(value: unknown): value is AnnotationColor {
  return (
    typeof value === 'string' &&
    ANNOTATION_COLORS.some((entry) => entry.hex === value)
  )
}

function isValidStrokeSize(value: unknown): value is StrokeSize {
  return (
    typeof value === 'number' &&
    STROKE_SIZES.some((entry) => entry.value === value)
  )
}

export function loadScreenshotPrefs(): ScreenshotPreferences {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (!raw) {
      return { color: DEFAULT_COLOR, strokeSize: DEFAULT_STROKE_SIZE }
    }
    const parsed: unknown = JSON.parse(raw)
    if (typeof parsed === 'object' && parsed !== null) {
      const record = parsed as Record<string, unknown>
      return {
        color: isValidColor(record.color) ? record.color : DEFAULT_COLOR,
        strokeSize: isValidStrokeSize(record.strokeSize)
          ? record.strokeSize
          : DEFAULT_STROKE_SIZE,
      }
    }
  } catch {
    // Ignore storage access errors in restricted webviews.
  }
  return { color: DEFAULT_COLOR, strokeSize: DEFAULT_STROKE_SIZE }
}

export function saveScreenshotPrefs(prefs: ScreenshotPreferences): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs))
  } catch {
    // Ignore storage write errors in restricted webviews.
  }
}
