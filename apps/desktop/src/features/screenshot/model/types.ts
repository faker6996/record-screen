export type ToolId =
  | 'select'
  | 'rect'
  | 'ellipse'
  | 'arrow'
  | 'line'
  | 'pen'
  | 'highlighter'
  | 'text'
  | 'step'
  | 'blur'

export type ResizeHandle = 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w'

export interface Point {
  x: number
  y: number
}

export interface Rect {
  x: number
  y: number
  width: number
  height: number
}

export const ANNOTATION_COLORS = [
  { hex: '#ef4444', name: 'Red' },
  { hex: '#f59e0b', name: 'Amber' },
  { hex: '#22c55e', name: 'Green' },
  { hex: '#3b82f6', name: 'Blue' },
  { hex: '#111827', name: 'Black' },
  { hex: '#ffffff', name: 'White' },
] as const

export type AnnotationColor = (typeof ANNOTATION_COLORS)[number]['hex']

export const STROKE_SIZES = [
  { value: 2, label: 'Small' },
  { value: 4, label: 'Medium' },
  { value: 8, label: 'Large' },
] as const

export type StrokeSize = (typeof STROKE_SIZES)[number]['value']

export const DEFAULT_COLOR: AnnotationColor = '#ef4444'
export const DEFAULT_STROKE_SIZE: StrokeSize = 4

export interface RectAnnotation {
  id: string
  type: 'rect'
  x: number
  y: number
  width: number
  height: number
  color: string
  strokeWidth: number
}

export interface EllipseAnnotation {
  id: string
  type: 'ellipse'
  x: number
  y: number
  width: number
  height: number
  color: string
  strokeWidth: number
}

export interface ArrowAnnotation {
  id: string
  type: 'arrow'
  x1: number
  y1: number
  x2: number
  y2: number
  color: string
  strokeWidth: number
}

export interface LineAnnotation {
  id: string
  type: 'line'
  x1: number
  y1: number
  x2: number
  y2: number
  color: string
  strokeWidth: number
}

export interface PenAnnotation {
  id: string
  type: 'pen'
  points: Point[]
  color: string
  strokeWidth: number
}

export interface HighlighterAnnotation {
  id: string
  type: 'highlighter'
  points: Point[]
  color: string
  strokeWidth: number
}

export interface TextAnnotation {
  id: string
  type: 'text'
  x: number
  y: number
  text: string
  color: string
  fontSize: number
}

export interface StepAnnotation {
  id: string
  type: 'step'
  x: number
  y: number
  color: string
  radius: number
}

export interface BlurAnnotation {
  id: string
  type: 'blur'
  x: number
  y: number
  width: number
  height: number
}

export type Annotation =
  | RectAnnotation
  | EllipseAnnotation
  | ArrowAnnotation
  | LineAnnotation
  | PenAnnotation
  | HighlighterAnnotation
  | TextAnnotation
  | StepAnnotation
  | BlurAnnotation

export interface ViewportScale {
  scaleX: number
  scaleY: number
  viewportWidth: number
  viewportHeight: number
  imageWidth: number
  imageHeight: number
}

export interface ToolbarPosition {
  left: number
  top: number
  placement: 'below' | 'above' | 'inside'
}

export function fontSizeForStroke(strokeSize: StrokeSize): number {
  if (strokeSize <= 2) {
    return 18
  }
  if (strokeSize <= 4) {
    return 26
  }
  return 36
}

export function stepRadiusForStroke(strokeSize: StrokeSize): number {
  if (strokeSize <= 2) {
    return 14
  }
  if (strokeSize <= 4) {
    return 18
  }
  return 24
}
