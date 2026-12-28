import type {
  Annotation,
  Point,
  Rect,
  ResizeHandle,
  ToolbarPosition,
  ViewportScale,
} from './types'

export const MIN_DRAG_CSS_PX = 4
const HANDLE_HIT_RADIUS_CSS_PX = 12
const TOOLBAR_GAP_CSS_PX = 10
const VIEWPORT_MARGIN_CSS_PX = 8

export function computeViewportScale(
  imageWidth: number,
  imageHeight: number,
  viewportWidth: number,
  viewportHeight: number,
): ViewportScale {
  const safeViewportWidth = Math.max(1, viewportWidth)
  const safeViewportHeight = Math.max(1, viewportHeight)
  return {
    scaleX: imageWidth / safeViewportWidth,
    scaleY: imageHeight / safeViewportHeight,
    viewportWidth: safeViewportWidth,
    viewportHeight: safeViewportHeight,
    imageWidth,
    imageHeight,
  }
}

export function cssToImagePoint(
  clientX: number,
  clientY: number,
  scale: ViewportScale,
): Point {
  return {
    x: clamp(clientX * scale.scaleX, 0, scale.imageWidth),
    y: clamp(clientY * scale.scaleY, 0, scale.imageHeight),
  }
}

export function imageToCssRect(rect: Rect, scale: ViewportScale): Rect {
  return {
    x: rect.x / scale.scaleX,
    y: rect.y / scale.scaleY,
    width: rect.width / scale.scaleX,
    height: rect.height / scale.scaleY,
  }
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max)
}

export function normalizeRect(start: Point, end: Point): Rect {
  const x = Math.min(start.x, end.x)
  const y = Math.min(start.y, end.y)
  const width = Math.abs(end.x - start.x)
  const height = Math.abs(end.y - start.y)
  return { x, y, width, height }
}

export function constrainRectSquare(start: Point, end: Point): Rect {
  const dx = end.x - start.x
  const dy = end.y - start.y
  const side = Math.max(Math.abs(dx), Math.abs(dy))
  const constrainedEnd: Point = {
    x: start.x + (dx < 0 ? -side : side),
    y: start.y + (dy < 0 ? -side : side),
  }
  return normalizeRect(start, constrainedEnd)
}

export function constrainLineAngle(start: Point, end: Point): Point {
  const dx = end.x - start.x
  const dy = end.y - start.y
  const distance = Math.hypot(dx, dy)
  if (distance === 0) {
    return end
  }
  const angle = Math.atan2(dy, dx)
  const snapped = Math.round(angle / (Math.PI / 4)) * (Math.PI / 4)
  return {
    x: start.x + Math.cos(snapped) * distance,
    y: start.y + Math.sin(snapped) * distance,
  }
}

export function roundAndClampRectToImage(
  rect: Rect,
  imageWidth: number,
  imageHeight: number,
): Rect {
  const x1 = clamp(Math.round(rect.x), 0, imageWidth)
  const y1 = clamp(Math.round(rect.y), 0, imageHeight)
  const x2 = clamp(Math.round(rect.x + rect.width), 0, imageWidth)
  const y2 = clamp(Math.round(rect.y + rect.height), 0, imageHeight)
  const left = Math.min(x1, x2)
  const top = Math.min(y1, y2)
  const width = Math.max(1, Math.abs(x2 - x1))
  const height = Math.max(1, Math.abs(y2 - y1))
  return {
    x: Math.min(left, Math.max(0, imageWidth - width)),
    y: Math.min(top, Math.max(0, imageHeight - height)),
    width: Math.min(width, imageWidth),
    height: Math.min(height, imageHeight),
  }
}

export function moveRectWithinBounds(
  baseRect: Rect,
  deltaX: number,
  deltaY: number,
  imageWidth: number,
  imageHeight: number,
): Rect {
  const width = Math.min(Math.round(baseRect.width), imageWidth)
  const height = Math.min(Math.round(baseRect.height), imageHeight)
  const x = clamp(Math.round(baseRect.x + deltaX), 0, Math.max(0, imageWidth - width))
  const y = clamp(Math.round(baseRect.y + deltaY), 0, Math.max(0, imageHeight - height))
  return { x, y, width, height }
}

export function resizeRectWithinBounds(
  baseRect: Rect,
  handle: ResizeHandle,
  deltaX: number,
  deltaY: number,
  imageWidth: number,
  imageHeight: number,
): Rect {
  let left = baseRect.x
  let top = baseRect.y
  let right = baseRect.x + baseRect.width
  let bottom = baseRect.y + baseRect.height

  if (handle.includes('w')) {
    left += deltaX
  }
  if (handle.includes('e')) {
    right += deltaX
  }
  if (handle.includes('n')) {
    top += deltaY
  }
  if (handle.includes('s')) {
    bottom += deltaY
  }

  return roundAndClampRectToImage(
    normalizeRect({ x: left, y: top }, { x: right, y: bottom }),
    imageWidth,
    imageHeight,
  )
}

export function pointInRect(point: Point, rect: Rect): boolean {
  return (
    point.x >= rect.x &&
    point.x <= rect.x + rect.width &&
    point.y >= rect.y &&
    point.y <= rect.y + rect.height
  )
}

export function rectsOverlap(a: Rect, b: Rect): boolean {
  return (
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
  )
}

/** Image pixels per CSS pixel, so strokes and text keep their on-screen size on HiDPI displays. */
export function annotationScale(scale: ViewportScale): number {
  return Math.max(1, (scale.scaleX + scale.scaleY) / 2)
}

export function detectResizeHandle(
  cssPoint: Point,
  cssRect: Rect,
): ResizeHandle | null {
  const cx = cssRect.x + cssRect.width / 2
  const cy = cssRect.y + cssRect.height / 2
  const anchors: Array<{ handle: ResizeHandle; x: number; y: number }> = [
    { handle: 'nw', x: cssRect.x, y: cssRect.y },
    { handle: 'ne', x: cssRect.x + cssRect.width, y: cssRect.y },
    { handle: 'se', x: cssRect.x + cssRect.width, y: cssRect.y + cssRect.height },
    { handle: 'sw', x: cssRect.x, y: cssRect.y + cssRect.height },
    { handle: 'n', x: cx, y: cssRect.y },
    { handle: 'e', x: cssRect.x + cssRect.width, y: cy },
    { handle: 's', x: cx, y: cssRect.y + cssRect.height },
    { handle: 'w', x: cssRect.x, y: cy },
  ]

  // Inside the crop the handles shrink with it, so a small crop can still be drawn on.
  const inside = pointInRect(cssPoint, cssRect)
  const reachX = inside ? Math.min(HANDLE_HIT_RADIUS_CSS_PX, cssRect.width / 5) : HANDLE_HIT_RADIUS_CSS_PX
  const reachY = inside ? Math.min(HANDLE_HIT_RADIUS_CSS_PX, cssRect.height / 5) : HANDLE_HIT_RADIUS_CSS_PX
  for (const anchor of anchors) {
    if (
      Math.abs(cssPoint.x - anchor.x) <= reachX &&
      Math.abs(cssPoint.y - anchor.y) <= reachY
    ) {
      return anchor.handle
    }
  }
  return null
}

export function cursorForHandle(handle: ResizeHandle): string {
  switch (handle) {
    case 'nw':
    case 'se':
      return 'nwse-resize'
    case 'ne':
    case 'sw':
      return 'nesw-resize'
    case 'n':
    case 's':
      return 'ns-resize'
    case 'e':
    case 'w':
      return 'ew-resize'
  }
}

function overlapArea(a: Rect, b: Rect): number {
  const width = Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)
  const height = Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y)
  return Math.max(0, width) * Math.max(0, height)
}

/** The monitor that shows most of the crop, so controls never sit across a bezel. */
export function displayForRect(rect: Rect, displays: Rect[]): Rect {
  return displays.reduce((best, display) =>
    overlapArea(rect, display) > overlapArea(rect, best) ? display : best,
  )
}

/** The monitor that contains the top-left corner of the crop, where its size is shown. */
export function displayForCorner(rect: Rect, displays: Rect[]): Rect {
  return (
    displays.find(
      (display) =>
        rect.x >= display.x &&
        rect.x < display.x + display.width &&
        rect.y >= display.y &&
        rect.y < display.y + display.height,
    ) ?? displayForRect(rect, displays)
  )
}

export function computeToolbarPosition(
  cssSelection: Rect,
  toolbarWidth: number,
  toolbarHeight: number,
  display: Rect,
): ToolbarPosition {
  const displayRight = display.x + display.width
  const displayBottom = display.y + display.height
  // Only the part of the crop on this monitor matters for the placement.
  const cropLeft = clamp(cssSelection.x, display.x, displayRight)
  const cropRight = clamp(cssSelection.x + cssSelection.width, display.x, displayRight)
  const cropTop = clamp(cssSelection.y, display.y, displayBottom)
  const cropBottom = clamp(cssSelection.y + cssSelection.height, display.y, displayBottom)

  const minLeft = display.x + VIEWPORT_MARGIN_CSS_PX
  const maxLeft = Math.max(minLeft, displayRight - toolbarWidth - VIEWPORT_MARGIN_CSS_PX)
  const left = clamp((cropLeft + cropRight) / 2 - toolbarWidth / 2, minLeft, maxLeft)

  const belowTop = cropBottom + TOOLBAR_GAP_CSS_PX
  if (belowTop + toolbarHeight + VIEWPORT_MARGIN_CSS_PX <= displayBottom) {
    return { left, top: belowTop, placement: 'below' }
  }

  const minTop = display.y + VIEWPORT_MARGIN_CSS_PX
  const aboveTop = cropTop - toolbarHeight - TOOLBAR_GAP_CSS_PX
  if (aboveTop >= minTop) {
    return { left, top: aboveTop, placement: 'above' }
  }

  const maxTop = Math.max(minTop, displayBottom - toolbarHeight - VIEWPORT_MARGIN_CSS_PX)
  const insideTop = clamp(cropBottom - toolbarHeight - TOOLBAR_GAP_CSS_PX, minTop, maxTop)
  return { left, top: insideTop, placement: 'inside' }
}

export function translateAnnotation(
  annotation: Annotation,
  dx: number,
  dy: number,
): Annotation {
  switch (annotation.type) {
    case 'rect':
    case 'ellipse':
    case 'blur':
      return { ...annotation, x: annotation.x + dx, y: annotation.y + dy }
    case 'arrow':
    case 'line':
      return {
        ...annotation,
        x1: annotation.x1 + dx,
        y1: annotation.y1 + dy,
        x2: annotation.x2 + dx,
        y2: annotation.y2 + dy,
      }
    case 'pen':
    case 'highlighter':
      return {
        ...annotation,
        points: annotation.points.map((pt) => ({ x: pt.x + dx, y: pt.y + dy })),
      }
    case 'text':
    case 'step':
      return { ...annotation, x: annotation.x + dx, y: annotation.y + dy }
  }
}

export function getAnnotationBounds(annotation: Annotation): Rect {
  switch (annotation.type) {
    case 'rect':
    case 'ellipse':
    case 'blur':
      return {
        x: annotation.x,
        y: annotation.y,
        width: annotation.width,
        height: annotation.height,
      }
    case 'arrow':
    case 'line': {
      const pad = Math.max(annotation.strokeWidth * 2, 8)
      const x = Math.min(annotation.x1, annotation.x2) - pad
      const y = Math.min(annotation.y1, annotation.y2) - pad
      const width = Math.abs(annotation.x2 - annotation.x1) + pad * 2
      const height = Math.abs(annotation.y2 - annotation.y1) + pad * 2
      return { x, y, width, height }
    }
    case 'pen':
    case 'highlighter': {
      if (annotation.points.length === 0) {
        return { x: 0, y: 0, width: 0, height: 0 }
      }
      let minX = Infinity
      let minY = Infinity
      let maxX = -Infinity
      let maxY = -Infinity
      for (const pt of annotation.points) {
        if (pt.x < minX) minX = pt.x
        if (pt.y < minY) minY = pt.y
        if (pt.x > maxX) maxX = pt.x
        if (pt.y > maxY) maxY = pt.y
      }
      const pad =
        annotation.type === 'highlighter'
          ? annotation.strokeWidth * 2
          : Math.max(annotation.strokeWidth, 4)
      return {
        x: minX - pad,
        y: minY - pad,
        width: maxX - minX + pad * 2,
        height: maxY - minY + pad * 2,
      }
    }
    case 'text': {
      const lines = annotation.text.split('\n')
      const maxChars = Math.max(1, ...lines.map((line) => line.length))
      const lineHeight = annotation.fontSize * 1.25
      const width = Math.max(annotation.fontSize, maxChars * annotation.fontSize * 0.62)
      const height = lines.length * lineHeight
      return {
        x: annotation.x,
        y: annotation.y,
        width,
        height,
      }
    }
    case 'step': {
      const r = annotation.radius
      return {
        x: annotation.x - r,
        y: annotation.y - r,
        width: r * 2,
        height: r * 2,
      }
    }
  }
}
