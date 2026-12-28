import { getAnnotationBounds, pointInRect } from './geometry'
import type { Annotation, Point } from './types'

function distanceToSegment(point: Point, a: Point, b: Point): number {
  const dx = b.x - a.x
  const dy = b.y - a.y
  const lenSq = dx * dx + dy * dy
  if (lenSq === 0) {
    return Math.hypot(point.x - a.x, point.y - a.y)
  }
  const t = Math.max(0, Math.min(1, ((point.x - a.x) * dx + (point.y - a.y) * dy) / lenSq))
  const projX = a.x + t * dx
  const projY = a.y + t * dy
  return Math.hypot(point.x - projX, point.y - projY)
}

function hitTestSingle(
  annotation: Annotation,
  point: Point,
  tolerance: number,
): boolean {
  switch (annotation.type) {
    case 'rect': {
      const tol = Math.max(tolerance, annotation.strokeWidth / 2 + 4)
      const outer = {
        x: annotation.x - tol,
        y: annotation.y - tol,
        width: annotation.width + tol * 2,
        height: annotation.height + tol * 2,
      }
      if (!pointInRect(point, outer)) {
        return false
      }
      if (annotation.width <= tol * 2 || annotation.height <= tol * 2) {
        return true
      }
      const inner = {
        x: annotation.x + tol,
        y: annotation.y + tol,
        width: annotation.width - tol * 2,
        height: annotation.height - tol * 2,
      }
      return !pointInRect(point, inner)
    }

    case 'ellipse': {
      const rx = annotation.width / 2
      const ry = annotation.height / 2
      if (rx <= 0 || ry <= 0) {
        return false
      }
      const cx = annotation.x + rx
      const cy = annotation.y + ry
      const tol = Math.max(tolerance, annotation.strokeWidth / 2 + 4)
      const normOuter =
        ((point.x - cx) / (rx + tol)) ** 2 + ((point.y - cy) / (ry + tol)) ** 2
      if (normOuter > 1) {
        return false
      }
      if (rx <= tol || ry <= tol) {
        return true
      }
      const normInner =
        ((point.x - cx) / (rx - tol)) ** 2 + ((point.y - cy) / (ry - tol)) ** 2
      return normInner >= 1
    }

    case 'arrow':
    case 'line': {
      const tol = Math.max(tolerance, annotation.strokeWidth / 2 + 6)
      return (
        distanceToSegment(
          point,
          { x: annotation.x1, y: annotation.y1 },
          { x: annotation.x2, y: annotation.y2 },
        ) <= tol
      )
    }

    case 'pen':
    case 'highlighter': {
      if (annotation.points.length === 0) {
        return false
      }
      const halfWidth =
        annotation.type === 'highlighter'
          ? annotation.strokeWidth * 2
          : annotation.strokeWidth / 2
      const tol = Math.max(tolerance, halfWidth + 4)
      if (annotation.points.length === 1) {
        const only = annotation.points[0]
        return Math.hypot(point.x - only.x, point.y - only.y) <= tol
      }
      for (let i = 1; i < annotation.points.length; i += 1) {
        if (distanceToSegment(point, annotation.points[i - 1], annotation.points[i]) <= tol) {
          return true
        }
      }
      return false
    }

    case 'text': {
      const bounds = getAnnotationBounds(annotation)
      const expanded = {
        x: bounds.x - tolerance,
        y: bounds.y - tolerance,
        width: bounds.width + tolerance * 2,
        height: bounds.height + tolerance * 2,
      }
      return pointInRect(point, expanded)
    }

    case 'step': {
      return (
        Math.hypot(point.x - annotation.x, point.y - annotation.y) <=
        annotation.radius + tolerance
      )
    }

    case 'blur': {
      return pointInRect(point, {
        x: annotation.x,
        y: annotation.y,
        width: annotation.width,
        height: annotation.height,
      })
    }
  }
}

/** Hit-test annotations in visual top-to-bottom order (non-blur above blur). */
export function hitTestAnnotations(
  annotations: Annotation[],
  point: Point,
  tolerance = 8,
): Annotation | null {
  for (let i = annotations.length - 1; i >= 0; i -= 1) {
    const item = annotations[i]
    if (item.type !== 'blur' && hitTestSingle(item, point, tolerance)) {
      return item
    }
  }
  for (let i = annotations.length - 1; i >= 0; i -= 1) {
    const item = annotations[i]
    if (item.type === 'blur' && hitTestSingle(item, point, tolerance)) {
      return item
    }
  }
  return null
}
