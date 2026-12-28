import { clamp, getAnnotationBounds, rectsOverlap } from './geometry'
import type { Annotation, BlurAnnotation, Point, Rect } from './types'

const ANNOTATION_FONT_FAMILY = '"IBM Plex Sans", "Segoe UI", system-ui, sans-serif'

function isLightColor(hex: string): boolean {
  const normalized = hex.replace('#', '')
  if (normalized.length !== 6) {
    return false
  }
  const r = parseInt(normalized.slice(0, 2), 16)
  const g = parseInt(normalized.slice(2, 4), 16)
  const b = parseInt(normalized.slice(4, 6), 16)
  const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255
  return luminance > 0.65
}

function drawSmoothedPath(ctx: CanvasRenderingContext2D, points: Point[]) {
  if (points.length === 0) {
    return
  }
  ctx.beginPath()
  if (points.length === 1) {
    ctx.moveTo(points[0].x, points[0].y)
    ctx.lineTo(points[0].x + 0.01, points[0].y + 0.01)
    ctx.stroke()
    return
  }
  ctx.moveTo(points[0].x, points[0].y)
  for (let i = 1; i < points.length - 1; i += 1) {
    const midX = (points[i].x + points[i + 1].x) / 2
    const midY = (points[i].y + points[i + 1].y) / 2
    ctx.quadraticCurveTo(points[i].x, points[i].y, midX, midY)
  }
  const last = points[points.length - 1]
  ctx.lineTo(last.x, last.y)
  ctx.stroke()
}

function drawPixelateBlur(
  ctx: CanvasRenderingContext2D,
  source: ImageData,
  blur: BlurAnnotation,
) {
  const x1 = clamp(Math.floor(blur.x), 0, source.width)
  const y1 = clamp(Math.floor(blur.y), 0, source.height)
  const x2 = clamp(Math.ceil(blur.x + blur.width), 0, source.width)
  const y2 = clamp(Math.ceil(blur.y + blur.height), 0, source.height)
  const rw = x2 - x1
  const rh = y2 - y1
  if (rw <= 0 || rh <= 0) {
    return
  }

  // Split the region evenly so no leftover sliver is averaged over just a pixel or two.
  const blockSize = clamp(Math.round(Math.max(rw, rh) / 10), 16, 64)
  const columns = Math.max(1, Math.floor(rw / blockSize))
  const rows = Math.max(1, Math.floor(rh / blockSize))
  // Large blocks are sampled on a grid: this runs on every pointer move while drawing.
  const stride = Math.max(1, Math.floor(blockSize / 16))
  const { data, width } = source

  ctx.save()
  ctx.globalAlpha = 1
  ctx.globalCompositeOperation = 'source-over'

  for (let row = 0; row < rows; row += 1) {
    const top = y1 + Math.floor((row * rh) / rows)
    const bottom = y1 + Math.floor(((row + 1) * rh) / rows)
    for (let column = 0; column < columns; column += 1) {
      const left = x1 + Math.floor((column * rw) / columns)
      const right = x1 + Math.floor(((column + 1) * rw) / columns)
      let r = 0
      let g = 0
      let b = 0
      let count = 0
      for (let py = top; py < bottom; py += stride) {
        for (let px = left; px < right; px += stride) {
          const idx = (py * width + px) * 4
          r += data[idx]
          g += data[idx + 1]
          b += data[idx + 2]
          count += 1
        }
      }
      ctx.fillStyle = `rgb(${Math.round(r / count)}, ${Math.round(g / count)}, ${Math.round(b / count)})`
      ctx.fillRect(left, top, right - left, bottom - top)
    }
  }

  ctx.restore()
}

function drawAnnotationShape(
  ctx: CanvasRenderingContext2D,
  annotation: Annotation,
  stepNumber: number,
) {
  ctx.save()
  ctx.lineCap = 'round'
  ctx.lineJoin = 'round'

  switch (annotation.type) {
    case 'rect': {
      ctx.strokeStyle = annotation.color
      ctx.lineWidth = annotation.strokeWidth
      ctx.strokeRect(
        annotation.x,
        annotation.y,
        annotation.width,
        annotation.height,
      )
      break
    }

    case 'ellipse': {
      const rx = annotation.width / 2
      const ry = annotation.height / 2
      if (rx > 0 && ry > 0) {
        ctx.strokeStyle = annotation.color
        ctx.lineWidth = annotation.strokeWidth
        ctx.beginPath()
        ctx.ellipse(
          annotation.x + rx,
          annotation.y + ry,
          rx,
          ry,
          0,
          0,
          Math.PI * 2,
        )
        ctx.stroke()
      }
      break
    }

    case 'line': {
      ctx.strokeStyle = annotation.color
      ctx.lineWidth = annotation.strokeWidth
      ctx.beginPath()
      ctx.moveTo(annotation.x1, annotation.y1)
      ctx.lineTo(annotation.x2, annotation.y2)
      ctx.stroke()
      break
    }

    case 'arrow': {
      const dx = annotation.x2 - annotation.x1
      const dy = annotation.y2 - annotation.y1
      const length = Math.hypot(dx, dy)
      if (length < 1) {
        break
      }
      const angle = Math.atan2(dy, dx)
      const headLength = Math.max(14, annotation.strokeWidth * 4.2)
      const headAngle = Math.PI / 6
      const shaftEndX = annotation.x2 - Math.cos(angle) * (headLength * 0.65)
      const shaftEndY = annotation.y2 - Math.sin(angle) * (headLength * 0.65)

      ctx.strokeStyle = annotation.color
      ctx.fillStyle = annotation.color
      ctx.lineWidth = annotation.strokeWidth

      ctx.beginPath()
      ctx.moveTo(annotation.x1, annotation.y1)
      ctx.lineTo(shaftEndX, shaftEndY)
      ctx.stroke()

      ctx.beginPath()
      ctx.moveTo(annotation.x2, annotation.y2)
      ctx.lineTo(
        annotation.x2 - headLength * Math.cos(angle - headAngle),
        annotation.y2 - headLength * Math.sin(angle - headAngle),
      )
      ctx.lineTo(
        annotation.x2 - headLength * Math.cos(angle + headAngle),
        annotation.y2 - headLength * Math.sin(angle + headAngle),
      )
      ctx.closePath()
      ctx.fill()
      break
    }

    case 'pen': {
      ctx.strokeStyle = annotation.color
      ctx.lineWidth = annotation.strokeWidth
      drawSmoothedPath(ctx, annotation.points)
      break
    }

    case 'highlighter': {
      ctx.globalAlpha = 0.35
      ctx.strokeStyle = annotation.color
      ctx.lineWidth = annotation.strokeWidth * 4
      drawSmoothedPath(ctx, annotation.points)
      break
    }

    case 'text': {
      const lines = annotation.text.split('\n')
      const lineHeight = annotation.fontSize * 1.25
      ctx.font = `600 ${annotation.fontSize}px ${ANNOTATION_FONT_FAMILY}`
      ctx.fillStyle = annotation.color
      // Place the baseline where CSS puts it, so text does not jump when the input commits.
      const metrics = ctx.measureText('M')
      const ascent = metrics.fontBoundingBoxAscent
      const baseline = (lineHeight - ascent - metrics.fontBoundingBoxDescent) / 2 + ascent
      ctx.shadowColor = isLightColor(annotation.color)
        ? 'rgba(17, 24, 39, 0.55)'
        : 'rgba(255, 255, 255, 0.35)'
      ctx.shadowBlur = 2
      ctx.shadowOffsetX = 0
      ctx.shadowOffsetY = 1
      lines.forEach((line, index) => {
        ctx.fillText(line, annotation.x, annotation.y + baseline + index * lineHeight)
      })
      break
    }

    case 'step': {
      const { x, y, radius, color } = annotation
      const light = isLightColor(color)
      ctx.fillStyle = color
      ctx.beginPath()
      ctx.arc(x, y, radius, 0, Math.PI * 2)
      ctx.fill()

      ctx.lineWidth = Math.max(2, radius / 9)
      ctx.strokeStyle = light ? '#111827' : '#ffffff'
      ctx.stroke()

      ctx.fillStyle = light ? '#111827' : '#ffffff'
      ctx.font = `700 ${Math.round(radius * 1.05)}px ${ANNOTATION_FONT_FAMILY}`
      ctx.textAlign = 'center'
      ctx.textBaseline = 'middle'
      ctx.fillText(String(stepNumber), x, y + 0.5)
      break
    }

    case 'blur':
      break
  }

  ctx.restore()
}

/** Shared annotation renderer used identically by both preview and PNG export. */
export function renderAnnotations(
  ctx: CanvasRenderingContext2D,
  sourceImageData: ImageData,
  annotations: Annotation[],
  selection: Rect,
  draft: Annotation | null = null,
) {
  const all = draft ? [...annotations, draft] : annotations

  // Blur always renders below every other annotation.
  for (const item of all) {
    if (item.type === 'blur') {
      drawPixelateBlur(ctx, sourceImageData, item)
    }
  }

  let stepCounter = 0
  for (const item of all) {
    if (item.type === 'blur') {
      continue
    }
    if (item.type === 'step') {
      if (!rectsOverlap(getAnnotationBounds(item), selection)) {
        continue // Cropped out: do not let it consume a number.
      }
      stepCounter += 1
    }
    drawAnnotationShape(ctx, item, stepCounter)
  }
}

export interface PreviewRenderParams {
  sourceImageData: ImageData
  selection: Rect | null
  annotations: Annotation[]
  draft: Annotation | null
  selectedId: string | null
  scaleX: number
  scaleY: number
}

export function renderPreviewStage(
  ctx: CanvasRenderingContext2D,
  params: PreviewRenderParams,
) {
  const {
    sourceImageData,
    selection,
    annotations,
    draft,
    selectedId,
    scaleX,
    scaleY,
  } = params
  const width = sourceImageData.width
  const height = sourceImageData.height

  ctx.clearRect(0, 0, width, height)

  // Dim outside the selection (or the whole screen before selecting).
  ctx.save()
  ctx.fillStyle = 'rgba(0, 0, 0, 0.45)'
  if (!selection) {
    ctx.fillRect(0, 0, width, height)
    ctx.restore()
    return
  }

  ctx.beginPath()
  ctx.rect(0, 0, width, height)
  ctx.rect(selection.x, selection.y, selection.width, selection.height)
  ctx.fill('evenodd')
  ctx.restore()

  // Clip annotations strictly to the selection region.
  ctx.save()
  ctx.beginPath()
  ctx.rect(selection.x, selection.y, selection.width, selection.height)
  ctx.clip()
  renderAnnotations(ctx, sourceImageData, annotations, selection, draft)

  if (selectedId) {
    const selected = annotations.find((item) => item.id === selectedId)
    if (selected) {
      const bounds = getAnnotationBounds(selected)
      const stroke = Math.max(1.5, scaleX * 1.5)
      ctx.save()
      ctx.strokeStyle = '#3b82f6'
      ctx.lineWidth = stroke
      ctx.setLineDash([stroke * 4, stroke * 3])
      ctx.strokeRect(bounds.x, bounds.y, bounds.width, bounds.height)
      ctx.restore()
    }
  }
  ctx.restore()

  // Crisp selection border + 8 resize handles.
  const borderWidth = Math.max(1.5, ((scaleX + scaleY) / 2) * 1.5)
  ctx.save()
  ctx.strokeStyle = '#ffffff'
  ctx.lineWidth = borderWidth
  ctx.strokeRect(
    selection.x + borderWidth / 2,
    selection.y + borderWidth / 2,
    Math.max(0, selection.width - borderWidth),
    Math.max(0, selection.height - borderWidth),
  )

  const handleRadius = Math.max(4.5, ((scaleX + scaleY) / 2) * 5)
  const cx = selection.x + selection.width / 2
  const cy = selection.y + selection.height / 2
  const handles: Point[] = [
    { x: selection.x, y: selection.y },
    { x: cx, y: selection.y },
    { x: selection.x + selection.width, y: selection.y },
    { x: selection.x + selection.width, y: cy },
    { x: selection.x + selection.width, y: selection.y + selection.height },
    { x: cx, y: selection.y + selection.height },
    { x: selection.x, y: selection.y + selection.height },
    { x: selection.x, y: cy },
  ]

  ctx.fillStyle = '#ffffff'
  ctx.strokeStyle = '#111827'
  ctx.lineWidth = Math.max(1, ((scaleX + scaleY) / 2) * 1.25)
  for (const pt of handles) {
    ctx.beginPath()
    ctx.arc(pt.x, pt.y, handleRadius, 0, Math.PI * 2)
    ctx.fill()
    ctx.stroke()
  }
  ctx.restore()
}

export async function exportSelectionToPng(
  sourceBitmap: ImageBitmap,
  sourceImageData: ImageData,
  selection: Rect,
  annotations: Annotation[],
): Promise<Blob> {
  const exportWidth = Math.max(1, Math.round(selection.width))
  const exportHeight = Math.max(1, Math.round(selection.height))
  const sx = Math.round(selection.x)
  const sy = Math.round(selection.y)

  const canvas = document.createElement('canvas')
  canvas.width = exportWidth
  canvas.height = exportHeight
  const ctx = canvas.getContext('2d')
  if (!ctx) {
    throw new Error('Canvas 2D is unavailable for export.')
  }

  // Exact 1:1 integer pixel copy ensures unannotated pixels are byte-identical to the source frame.
  ctx.drawImage(
    sourceBitmap,
    sx,
    sy,
    exportWidth,
    exportHeight,
    0,
    0,
    exportWidth,
    exportHeight,
  )

  ctx.save()
  ctx.translate(-sx, -sy)
  renderAnnotations(ctx, sourceImageData, annotations, selection)
  ctx.restore()

  return new Promise((resolve, reject) => {
    canvas.toBlob(
      (blob) =>
        blob
          ? resolve(blob)
          : reject(new Error('Unable to encode the annotated screenshot.')),
      'image/png',
    )
  })
}
