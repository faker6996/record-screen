import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from 'react'
import { screenshotClient, type ScreenshotSaveMode } from '../../../services/screenshot-client'
import {
  MIN_DRAG_CSS_PX,
  annotationScale,
  clamp,
  computeViewportScale,
  constrainLineAngle,
  constrainRectSquare,
  cssToImagePoint,
  cursorForHandle,
  detectResizeHandle,
  imageToCssRect,
  moveRectWithinBounds,
  normalizeRect,
  pointInRect,
  resizeRectWithinBounds,
  roundAndClampRectToImage,
  translateAnnotation,
} from '../model/geometry'
import { historyReducer, initialHistoryState } from '../model/history'
import { hitTestAnnotations } from '../model/hit-test'
import { loadScreenshotPrefs, saveScreenshotPrefs } from '../model/preferences'
import { exportSelectionToPng, renderPreviewStage } from '../model/renderer'
import {
  fontSizeForStroke,
  stepRadiusForStroke,
  type Annotation,
  type AnnotationColor,
  type Point,
  type Rect,
  type ResizeHandle,
  type StrokeSize,
  type ToolId,
} from '../model/types'
import { ScreenshotToolbar } from './ScreenshotToolbar'

interface LoadedFrame {
  bitmap: ImageBitmap
  imageData: ImageData
  width: number
  height: number
}

interface TextDraft {
  x: number
  y: number
  value: string
  color: string
  fontSize: number
}

type ActiveDrag =
  | {
      kind: 'select-draw'
      startCss: Point
      startImg: Point
      currentRect: Rect | null
    }
  | {
      kind: 'select-resize'
      handle: ResizeHandle
      startImg: Point
      baseRect: Rect
      currentRect: Rect
    }
  | {
      kind: 'select-move'
      startImg: Point
      baseRect: Rect
      currentRect: Rect
    }
  | {
      kind: 'shape-draw'
      tool: Exclude<ToolId, 'select' | 'text' | 'step'>
      startCss: Point
      startImg: Point
      draft: Annotation | null
    }
  | {
      kind: 'shape-move'
      id: string
      startImg: Point
      baseAnnotation: Annotation
      currentAnnotation: Annotation
      moved: boolean
    }

const SHORTCUT_TO_TOOL: Record<string, ToolId> = {
  v: 'select',
  r: 'rect',
  o: 'ellipse',
  a: 'arrow',
  l: 'line',
  p: 'pen',
  h: 'highlighter',
  t: 'text',
  n: 'step',
  b: 'blur',
}

/** Tauri commands reject with a plain string, browser APIs with an Error. */
function errorMessage(error: unknown, fallback: string): string {
  if (typeof error === 'string' && error) {
    return error
  }
  return error instanceof Error ? error.message : fallback
}

let nextAnnotationCounter = 1
function createAnnotationId(prefix: string): string {
  const id = `${prefix}-${nextAnnotationCounter}`
  nextAnnotationCounter += 1
  return id
}

function buildShapeDraft(
  tool: Exclude<ToolId, 'select' | 'text' | 'step'>,
  start: Point,
  current: Point,
  shiftKey: boolean,
  color: AnnotationColor,
  strokeWidth: number,
  previousDraft: Annotation | null,
): Annotation {
  const id = previousDraft?.id ?? createAnnotationId(tool)
  switch (tool) {
    case 'rect': {
      const rect = shiftKey
        ? constrainRectSquare(start, current)
        : normalizeRect(start, current)
      return {
        id,
        type: 'rect',
        ...rect,
        color,
        strokeWidth,
      }
    }
    case 'ellipse': {
      const rect = shiftKey
        ? constrainRectSquare(start, current)
        : normalizeRect(start, current)
      return {
        id,
        type: 'ellipse',
        ...rect,
        color,
        strokeWidth,
      }
    }
    case 'blur': {
      const rect = shiftKey
        ? constrainRectSquare(start, current)
        : normalizeRect(start, current)
      return {
        id,
        type: 'blur',
        ...rect,
      }
    }
    case 'arrow': {
      const end = shiftKey ? constrainLineAngle(start, current) : current
      return {
        id,
        type: 'arrow',
        x1: start.x,
        y1: start.y,
        x2: end.x,
        y2: end.y,
        color,
        strokeWidth,
      }
    }
    case 'line': {
      const end = shiftKey ? constrainLineAngle(start, current) : current
      return {
        id,
        type: 'line',
        x1: start.x,
        y1: start.y,
        x2: end.x,
        y2: end.y,
        color,
        strokeWidth,
      }
    }
    case 'pen':
    case 'highlighter': {
      if (
        previousDraft &&
        (previousDraft.type === 'pen' || previousDraft.type === 'highlighter')
      ) {
        // The gesture owns its draft until release, so append instead of copying every point.
        const last = previousDraft.points[previousDraft.points.length - 1]
        if (Math.hypot(current.x - last.x, current.y - last.y) >= 2) {
          previousDraft.points.push(current)
        }
        return previousDraft
      }
      return {
        id,
        type: tool,
        points: [start],
        color,
        strokeWidth,
      }
    }
  }
}

export function ScreenshotSurface() {
  const initialPrefs = useMemo(() => loadScreenshotPrefs(), [])

  const [frame, setFrame] = useState<LoadedFrame | null>(null)
  const [loadError, setLoadError] = useState<string | null>(null)
  const [viewport, setViewport] = useState(() => ({
    width: typeof window !== 'undefined' ? window.innerWidth : 1280,
    height: typeof window !== 'undefined' ? window.innerHeight : 720,
  }))
  const [history, dispatch] = useReducer(historyReducer, initialHistoryState)
  const [tool, setTool] = useState<ToolId>('rect')
  const [color, setColor] = useState<AnnotationColor>(initialPrefs.color)
  const [strokeSize, setStrokeSize] = useState<StrokeSize>(initialPrefs.strokeSize)
  const [textDraft, setTextDraft] = useState<TextDraft | null>(null)
  const [isSubmitting, setIsSubmitting] = useState(false)
  /** The crop is being dragged; the toolbar would sit at its old position, so hide it. */
  const [isAdjusting, setIsAdjusting] = useState(false)
  const [actionError, setActionError] = useState<string | null>(null)

  const frameCanvasRef = useRef<HTMLCanvasElement | null>(null)
  const stageCanvasRef = useRef<HTMLCanvasElement | null>(null)
  const badgeRef = useRef<HTMLDivElement | null>(null)
  const textareaRef = useRef<HTMLTextAreaElement | null>(null)
  const isComposingRef = useRef(false)

  const dragRef = useRef<ActiveDrag | null>(null)
  const rafRef = useRef<number | null>(null)
  const submittingRef = useRef(false)

  const scale = useMemo(
    () =>
      computeViewportScale(
        frame?.width ?? viewport.width,
        frame?.height ?? viewport.height,
        viewport.width,
        viewport.height,
      ),
    [frame?.height, frame?.width, viewport.height, viewport.width],
  )

  const stateRef = useRef({
    frame,
    history,
    scale,
    tool,
    color,
    strokeSize,
    textDraft,
  })
  useLayoutEffect(() => {
    stateRef.current = {
      frame,
      history,
      scale,
      tool,
      color,
      strokeSize,
      textDraft,
    }
  })

  useEffect(() => {
    function handleResize() {
      setViewport({
        width: window.innerWidth,
        height: window.innerHeight,
      })
    }
    window.addEventListener('resize', handleResize)
    return () => window.removeEventListener('resize', handleResize)
  }, [])

  // Load and decode the frozen frame safely under React StrictMode double-mount.
  useEffect(() => {
    let cancelled = false
    let loadedBitmap: ImageBitmap | null = null

    async function loadFrame() {
      try {
        const blob = await screenshotClient.getFrame()
        if (cancelled) {
          return
        }
        const bitmap = await createImageBitmap(blob)
        if (cancelled) {
          bitmap.close()
          return
        }
        loadedBitmap = bitmap

        const offscreen = document.createElement('canvas')
        offscreen.width = bitmap.width
        offscreen.height = bitmap.height
        const ctx = offscreen.getContext('2d')
        if (!ctx) {
          throw new Error('Canvas 2D is unavailable.')
        }
        ctx.drawImage(bitmap, 0, 0)
        const imageData = ctx.getImageData(0, 0, bitmap.width, bitmap.height)
        if (cancelled) {
          bitmap.close()
          loadedBitmap = null
          return
        }

        setFrame({
          bitmap,
          imageData,
          width: bitmap.width,
          height: bitmap.height,
        })
        setLoadError(null)
      } catch (err) {
        if (!cancelled) {
          setLoadError(errorMessage(err, 'Unable to load screenshot frame.'))
        }
      }
    }

    void loadFrame()
    return () => {
      cancelled = true
      if (loadedBitmap) {
        loadedBitmap.close()
        loadedBitmap = null
      }
    }
  }, [])

  // Paint the frozen frame once onto its dedicated canvas.
  useLayoutEffect(() => {
    if (!frame || !frameCanvasRef.current) {
      return
    }
    const canvas = frameCanvasRef.current
    canvas.width = frame.width
    canvas.height = frame.height
    const ctx = canvas.getContext('2d')
    if (!ctx) {
      return
    }
    ctx.clearRect(0, 0, frame.width, frame.height)
    ctx.drawImage(frame.bitmap, 0, 0)
  }, [frame])

  const renderStageNow = useCallback(() => {
    rafRef.current = null
    const {
      frame: currentFrame,
      history: currentHistory,
      scale: currentScale,
    } = stateRef.current
    const canvas = stageCanvasRef.current
    if (!currentFrame || !canvas) {
      return
    }

    if (canvas.width !== currentFrame.width || canvas.height !== currentFrame.height) {
      canvas.width = currentFrame.width
      canvas.height = currentFrame.height
    }

    const ctx = canvas.getContext('2d')
    if (!ctx) {
      return
    }

    const activeDrag = dragRef.current
    let effectiveSelection = currentHistory.present.selection
    let effectiveAnnotations = currentHistory.present.annotations
    let effectiveDraft: Annotation | null = null

    if (activeDrag) {
      if (activeDrag.kind === 'select-draw') {
        effectiveSelection = activeDrag.currentRect
      } else if (
        activeDrag.kind === 'select-resize' ||
        activeDrag.kind === 'select-move'
      ) {
        effectiveSelection = activeDrag.currentRect
      } else if (activeDrag.kind === 'shape-draw') {
        effectiveDraft = activeDrag.draft
      } else if (activeDrag.kind === 'shape-move') {
        effectiveAnnotations = currentHistory.present.annotations.map((item) =>
          item.id === activeDrag.id ? activeDrag.currentAnnotation : item,
        )
      }
    }

    renderPreviewStage(ctx, {
      sourceImageData: currentFrame.imageData,
      selection: effectiveSelection,
      annotations: effectiveAnnotations,
      draft: effectiveDraft,
      selectedId: currentHistory.selectedId,
      scaleX: currentScale.scaleX,
      scaleY: currentScale.scaleY,
    })

    const badge = badgeRef.current
    if (badge) {
      if (effectiveSelection) {
        const cssRect = imageToCssRect(effectiveSelection, currentScale)
        const insideTop = cssRect.y < 36
        const badgeTop = insideTop ? cssRect.y + 8 : cssRect.y - 32
        const badgeLeft = clamp(cssRect.x, 8, Math.max(8, currentScale.viewportWidth - 120))
        badge.hidden = false
        badge.style.left = `${Math.round(badgeLeft)}px`
        badge.style.top = `${Math.round(badgeTop)}px`
        badge.textContent = `${Math.round(effectiveSelection.width)} × ${Math.round(
          effectiveSelection.height,
        )}`
      } else {
        badge.hidden = true
      }
    }
  }, [])

  const scheduleRender = useCallback(() => {
    if (rafRef.current !== null) {
      return
    }
    rafRef.current = window.requestAnimationFrame(renderStageNow)
  }, [renderStageNow])

  useEffect(() => {
    scheduleRender()
  }, [frame, history, scale, scheduleRender])

  useEffect(() => {
    return () => {
      if (rafRef.current !== null) {
        window.cancelAnimationFrame(rafRef.current)
        rafRef.current = null
      }
    }
  }, [])

  // The window stays hidden until the first picture is drawn. Hidden windows may not run animation
  // frames, so draw synchronously. An error must reveal the window too, or it could not be read.
  useLayoutEffect(() => {
    if (!frame && !loadError) {
      return
    }
    renderStageNow()
    screenshotClient.ready().catch((err: unknown) => {
      setActionError(errorMessage(err, 'Unable to show the screenshot overlay.'))
    })
  }, [frame, loadError, renderStageNow])

  const isEditingText = textDraft !== null
  useEffect(() => {
    if (isEditingText) {
      isComposingRef.current = false // A draft closed mid-composition never sees compositionend.
      textareaRef.current?.focus()
    }
  }, [isEditingText])

  // Grow the input with its content: the exported text never wraps, so the input must not either.
  useLayoutEffect(() => {
    const element = textareaRef.current
    if (!element) {
      return
    }
    element.style.width = '0'
    element.style.height = '0'
    element.style.width = `${element.scrollWidth + 4}px`
    element.style.height = `${element.scrollHeight + 2}px`
  }, [textDraft, scale])

  const commitTextDraft = useCallback(() => {
    const draft = stateRef.current.textDraft
    if (!draft) {
      return
    }
    const trimmed = draft.value.trim()
    setTextDraft(null)
    if (trimmed.length === 0) {
      return
    }
    dispatch({
      type: 'ADD_ANNOTATION',
      annotation: {
        id: createAnnotationId('text'),
        type: 'text',
        x: draft.x,
        y: draft.y,
        text: trimmed,
        color: draft.color,
        fontSize: draft.fontSize,
      },
    })
  }, [])

  const handleSelectColor = useCallback((nextColor: AnnotationColor) => {
    setColor(nextColor)
    setTextDraft((prev) => (prev ? { ...prev, color: nextColor } : null))
    saveScreenshotPrefs({
      color: nextColor,
      strokeSize: stateRef.current.strokeSize,
    })
  }, [])

  const handleSelectStrokeSize = useCallback((nextSize: StrokeSize) => {
    setStrokeSize(nextSize)
    saveScreenshotPrefs({
      color: stateRef.current.color,
      strokeSize: nextSize,
    })
  }, [])

  const handleSelectTool = useCallback(
    (nextTool: ToolId) => {
      if (stateRef.current.textDraft) {
        commitTextDraft()
      }
      setTool(nextTool)
      if (nextTool !== 'select') {
        dispatch({ type: 'SELECT_ANNOTATION', id: null })
      }
    },
    [commitTextDraft],
  )

  const handleUndo = useCallback(() => {
    if (stateRef.current.textDraft) {
      commitTextDraft()
    }
    dispatch({ type: 'UNDO' })
  }, [commitTextDraft])

  const handleRedo = useCallback(() => {
    if (stateRef.current.textDraft) {
      commitTextDraft()
    }
    dispatch({ type: 'REDO' })
  }, [commitTextDraft])

  const handleCancel = useCallback(async () => {
    if (submittingRef.current) {
      return
    }
    submittingRef.current = true
    setIsSubmitting(true)
    setActionError(null)
    try {
      await screenshotClient.cancel()
    } catch (err) {
      setActionError(errorMessage(err, 'Unable to close screenshot overlay.'))
    } finally {
      submittingRef.current = false
      setIsSubmitting(false)
    }
  }, [])

  const runExportAction = useCallback(
    async (kind: 'copy' | ScreenshotSaveMode) => {
      // Mid-gesture the shape on screen is not in the document yet: exporting now would leave out,
      // for example, a blur that already looks applied.
      if (submittingRef.current || dragRef.current) {
        return
      }
      const {
        frame: currentFrame,
        history: currentHistory,
        textDraft: pendingText,
      } = stateRef.current
      const selection = currentHistory.present.selection
      if (!currentFrame || !selection) {
        return
      }

      let annotationsForExport = currentHistory.present.annotations
      if (pendingText) {
        const trimmed = pendingText.value.trim()
        setTextDraft(null)
        if (trimmed.length > 0) {
          const textAnnotation: Annotation = {
            id: createAnnotationId('text'),
            type: 'text',
            x: pendingText.x,
            y: pendingText.y,
            text: trimmed,
            color: pendingText.color,
            fontSize: pendingText.fontSize,
          }
          dispatch({ type: 'ADD_ANNOTATION', annotation: textAnnotation })
          annotationsForExport = [...annotationsForExport, textAnnotation]
        }
      }

      submittingRef.current = true
      setIsSubmitting(true)
      setActionError(null)
      try {
        const png = await exportSelectionToPng(
          currentFrame.bitmap,
          currentFrame.imageData,
          selection,
          annotationsForExport,
        )
        if (kind === 'copy') {
          await screenshotClient.copy(png)
        } else {
          await screenshotClient.save(png, kind)
        }
      } catch (err) {
        setActionError(errorMessage(err, 'Unable to export screenshot.'))
      } finally {
        submittingRef.current = false
        setIsSubmitting(false)
      }
    },
    [],
  )

  const handleCancelClick = useCallback(() => {
    void handleCancel()
  }, [handleCancel])

  const handleCopy = useCallback(() => {
    void runExportAction('copy')
  }, [runExportAction])

  const handleSaveQuick = useCallback(() => {
    void runExportAction('quick')
  }, [runExportAction])

  const handleSaveDialog = useCallback(() => {
    void runExportAction('dialog')
  }, [runExportAction])

  // Global keyboard handler — active from the very first render, before the frame loads.
  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (submittingRef.current) {
        event.preventDefault()
        return
      }
      const target = event.target as HTMLElement | null
      const inTextInput =
        target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement

      if (event.key === 'Escape') {
        if (inTextInput) {
          // Let the textarea's own keydown handle Escape (respecting IME composition).
          return
        }
        event.preventDefault()

        if (stateRef.current.textDraft) {
          setTextDraft(null)
          return
        }
        if (dragRef.current) {
          dragRef.current = null
          setIsAdjusting(false)
          scheduleRender()
          return
        }
        if (stateRef.current.history.selectedId !== null) {
          dispatch({ type: 'SELECT_ANNOTATION', id: null })
          return
        }
        if (stateRef.current.history.present.selection !== null) {
          dispatch({ type: 'CLEAR_SELECTION' })
          return
        }
        void handleCancel()
        return
      }

      const mod = event.ctrlKey || event.metaKey
      if (dragRef.current) {
        if (mod || event.key === 'Enter') {
          event.preventDefault()
        }
        return
      }
      if (inTextInput || stateRef.current.textDraft) {
        return
      }

      const lowerKey = event.key.toLowerCase()

      if (mod) {
        if (lowerKey === 'a') {
          const currentFrame = stateRef.current.frame
          if (currentFrame) {
            event.preventDefault()
            dispatch({
              type: 'SET_SELECTION',
              selection: {
                x: 0,
                y: 0,
                width: currentFrame.width,
                height: currentFrame.height,
              },
            })
          }
          return
        }

        if (lowerKey === 'z' && !event.shiftKey) {
          event.preventDefault()
          dispatch({ type: 'UNDO' })
          return
        }

        if ((lowerKey === 'z' && event.shiftKey) || lowerKey === 'y') {
          event.preventDefault()
          dispatch({ type: 'REDO' })
          return
        }

        if (lowerKey === 'c' && stateRef.current.history.present.selection) {
          event.preventDefault()
          void runExportAction('copy')
          return
        }

        if (lowerKey === 's' && stateRef.current.history.present.selection) {
          event.preventDefault()
          void runExportAction(event.shiftKey ? 'dialog' : 'quick')
          return
        }
        return
      }

      if (event.altKey) {
        return
      }

      if (event.key === 'Enter' && stateRef.current.history.present.selection) {
        if (target instanceof HTMLButtonElement || event.repeat) {
          return // A button reached with Tab handles its own Enter.
        }
        event.preventDefault()
        void runExportAction('copy')
        return
      }

      if (
        (event.key === 'Delete' || event.key === 'Backspace') &&
        stateRef.current.history.selectedId !== null
      ) {
        event.preventDefault()
        dispatch({
          type: 'DELETE_ANNOTATION',
          id: stateRef.current.history.selectedId,
        })
        return
      }

      const mappedTool = SHORTCUT_TO_TOOL[lowerKey]
      if (mappedTool) {
        event.preventDefault()
        setTool(mappedTool)
        if (mappedTool !== 'select') {
          dispatch({ type: 'SELECT_ANNOTATION', id: null })
        }
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [handleCancel, runExportAction, scheduleRender])

  const updateHoverCursor = useCallback((clientX: number, clientY: number) => {
    const canvas = stageCanvasRef.current
    if (!canvas) {
      return
    }
    const { history: currentHistory, scale: currentScale, tool: currentTool } =
      stateRef.current
    const selection = currentHistory.present.selection
    if (!selection) {
      canvas.style.cursor = 'crosshair'
      return
    }

    const cssRect = imageToCssRect(selection, currentScale)
    const handle = detectResizeHandle({ x: clientX, y: clientY }, cssRect)
    if (handle) {
      canvas.style.cursor = cursorForHandle(handle)
      return
    }

    const imgPoint = cssToImagePoint(clientX, clientY, currentScale)
    if (pointInRect(imgPoint, selection)) {
      if (currentTool === 'select') {
        const hit = hitTestAnnotations(
          currentHistory.present.annotations,
          imgPoint,
          8 * ((currentScale.scaleX + currentScale.scaleY) / 2),
        )
        canvas.style.cursor = hit ? 'move' : 'grab'
      } else if (currentTool === 'text') {
        canvas.style.cursor = 'text'
      } else {
        canvas.style.cursor = 'crosshair'
      }
      return
    }

    canvas.style.cursor = 'crosshair'
  }, [])

  const handlePointerDown = useCallback(
    (event: ReactPointerEvent<HTMLCanvasElement>) => {
      if (event.button !== 0 || submittingRef.current) {
        return
      }
      const {
        frame: currentFrame,
        history: currentHistory,
        scale: currentScale,
        tool: currentTool,
        color: currentColor,
        strokeSize: currentStrokeSize,
        textDraft: currentTextDraft,
      } = stateRef.current

      if (!currentFrame) {
        return
      }

      if (currentTextDraft) {
        commitTextDraft()
      }

      event.preventDefault()
      event.currentTarget.setPointerCapture(event.pointerId)

      const cssPoint: Point = { x: event.clientX, y: event.clientY }
      const imgPoint = cssToImagePoint(event.clientX, event.clientY, currentScale)
      const selection = currentHistory.present.selection

      if (selection) {
        const cssRect = imageToCssRect(selection, currentScale)
        const handle = detectResizeHandle(cssPoint, cssRect)
        if (handle) {
          dragRef.current = {
            kind: 'select-resize',
            handle,
            startImg: imgPoint,
            baseRect: selection,
            currentRect: selection,
          }
          setIsAdjusting(true)
          return
        }

        if (pointInRect(imgPoint, selection)) {
          if (currentTool === 'select') {
            const tolerance = 8 * ((currentScale.scaleX + currentScale.scaleY) / 2)
            const hit = hitTestAnnotations(
              currentHistory.present.annotations,
              imgPoint,
              tolerance,
            )
            if (hit) {
              dispatch({ type: 'SELECT_ANNOTATION', id: hit.id })
              dragRef.current = {
                kind: 'shape-move',
                id: hit.id,
                startImg: imgPoint,
                baseAnnotation: hit,
                currentAnnotation: hit,
                moved: false,
              }
              return
            }

            dispatch({ type: 'SELECT_ANNOTATION', id: null })
            dragRef.current = {
              kind: 'select-move',
              startImg: imgPoint,
              baseRect: selection,
              currentRect: selection,
            }
            setIsAdjusting(true)
            return
          }

          if (currentTool === 'text') {
            const fontSize =
              fontSizeForStroke(currentStrokeSize) * annotationScale(currentScale)
            setTextDraft({
              x: clamp(imgPoint.x, selection.x, selection.x + selection.width - 16),
              y: clamp(imgPoint.y, selection.y, selection.y + selection.height - fontSize),
              value: '',
              color: currentColor,
              fontSize,
            })
            return
          }

          if (currentTool === 'step') {
            dispatch({
              type: 'ADD_ANNOTATION',
              annotation: {
                id: createAnnotationId('step'),
                type: 'step',
                x: imgPoint.x,
                y: imgPoint.y,
                color: currentColor,
                radius: stepRadiusForStroke(currentStrokeSize) * annotationScale(currentScale),
              },
            })
            return
          }

          // Drawing a shape inside the selection.
          dragRef.current = {
            kind: 'shape-draw',
            tool: currentTool,
            startCss: cssPoint,
            startImg: imgPoint,
            draft: buildShapeDraft(
              currentTool,
              imgPoint,
              imgPoint,
              event.shiftKey,
              currentColor,
              currentStrokeSize * annotationScale(currentScale),
              null,
            ),
          }
          scheduleRender()
          return
        }
      }

      // Start drawing a new region selection.
      dragRef.current = {
        kind: 'select-draw',
        startCss: cssPoint,
        startImg: imgPoint,
        currentRect: null,
      }
      setIsAdjusting(true)
    },
    [commitTextDraft, scheduleRender],
  )

  const updateDrag = useCallback(
    (activeDrag: ActiveDrag, event: ReactPointerEvent<HTMLCanvasElement>) => {
      const {
        frame: currentFrame,
        scale: currentScale,
        color: currentColor,
        strokeSize: currentStrokeSize,
      } = stateRef.current
      if (!currentFrame) {
        return
      }

      const imgPoint = cssToImagePoint(event.clientX, event.clientY, currentScale)

      if (activeDrag.kind === 'select-draw') {
        const dxCss = Math.abs(event.clientX - activeDrag.startCss.x)
        const dyCss = Math.abs(event.clientY - activeDrag.startCss.y)
        if (dxCss >= MIN_DRAG_CSS_PX && dyCss >= MIN_DRAG_CSS_PX) {
          activeDrag.currentRect = roundAndClampRectToImage(
            normalizeRect(activeDrag.startImg, imgPoint),
            currentFrame.width,
            currentFrame.height,
          )
        } else {
          activeDrag.currentRect = null
        }
        scheduleRender()
        return
      }

      if (activeDrag.kind === 'select-resize') {
        activeDrag.currentRect = resizeRectWithinBounds(
          activeDrag.baseRect,
          activeDrag.handle,
          imgPoint.x - activeDrag.startImg.x,
          imgPoint.y - activeDrag.startImg.y,
          currentFrame.width,
          currentFrame.height,
        )
        scheduleRender()
        return
      }

      if (activeDrag.kind === 'select-move') {
        activeDrag.currentRect = moveRectWithinBounds(
          activeDrag.baseRect,
          imgPoint.x - activeDrag.startImg.x,
          imgPoint.y - activeDrag.startImg.y,
          currentFrame.width,
          currentFrame.height,
        )
        scheduleRender()
        return
      }

      if (activeDrag.kind === 'shape-draw') {
        activeDrag.draft = buildShapeDraft(
          activeDrag.tool,
          activeDrag.startImg,
          imgPoint,
          event.shiftKey,
          currentColor,
          currentStrokeSize * annotationScale(currentScale),
          activeDrag.draft,
        )
        scheduleRender()
        return
      }

      if (activeDrag.kind === 'shape-move') {
        const dx = imgPoint.x - activeDrag.startImg.x
        const dy = imgPoint.y - activeDrag.startImg.y
        if (Math.abs(dx) >= 1 || Math.abs(dy) >= 1) {
          activeDrag.moved = true
        }
        activeDrag.currentAnnotation = translateAnnotation(
          activeDrag.baseAnnotation,
          dx,
          dy,
        )
        scheduleRender()
      }
    },
    [scheduleRender],
  )

  const handlePointerMove = useCallback(
    (event: ReactPointerEvent<HTMLCanvasElement>) => {
      if (dragRef.current) {
        updateDrag(dragRef.current, event)
      } else {
        updateHoverCursor(event.clientX, event.clientY)
      }
    },
    [updateDrag, updateHoverCursor],
  )

  const handlePointerUp = useCallback(
    (event: ReactPointerEvent<HTMLCanvasElement>) => {
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId)
      }
      setIsAdjusting(false)
      const activeDrag = dragRef.current
      if (!activeDrag) {
        return
      }
      // The release can land further than the last move event.
      updateDrag(activeDrag, event)
      dragRef.current = null

      if (activeDrag.kind === 'select-draw') {
        const dxCss = Math.abs(event.clientX - activeDrag.startCss.x)
        const dyCss = Math.abs(event.clientY - activeDrag.startCss.y)
        if (
          dxCss >= MIN_DRAG_CSS_PX &&
          dyCss >= MIN_DRAG_CSS_PX &&
          activeDrag.currentRect
        ) {
          dispatch({ type: 'SET_SELECTION', selection: activeDrag.currentRect })
        }
        scheduleRender()
        return
      }

      if (activeDrag.kind === 'select-resize' || activeDrag.kind === 'select-move') {
        dispatch({ type: 'SET_SELECTION', selection: activeDrag.currentRect })
        scheduleRender()
        return
      }

      if (activeDrag.kind === 'shape-draw') {
        const dxCss = Math.abs(event.clientX - activeDrag.startCss.x)
        const dyCss = Math.abs(event.clientY - activeDrag.startCss.y)
        const isFreehand =
          activeDrag.tool === 'pen' || activeDrag.tool === 'highlighter'
        const validDrag =
          isFreehand || Math.hypot(dxCss, dyCss) >= MIN_DRAG_CSS_PX
        if (validDrag && activeDrag.draft) {
          dispatch({ type: 'ADD_ANNOTATION', annotation: activeDrag.draft })
        }
        scheduleRender()
        return
      }

      if (activeDrag.kind === 'shape-move') {
        if (activeDrag.moved) {
          dispatch({
            type: 'MOVE_ANNOTATION',
            id: activeDrag.id,
            annotation: activeDrag.currentAnnotation,
          })
        }
        scheduleRender()
      }
    },
    [scheduleRender, updateDrag],
  )

  /** Also runs after every normal release, where the gesture is already committed. */
  const handleLostPointerCapture = useCallback(() => {
    if (dragRef.current) {
      dragRef.current = null
      setIsAdjusting(false)
      scheduleRender()
    }
  }, [scheduleRender])

  if (loadError) {
    return (
      <main
        className="screenshot screenshot--error"
        data-testid="screenshot-surface"
      >
        <section className="screenshot__error-card" role="alert">
          <h1>Unable to capture screen</h1>
          <p>{loadError}</p>
          {actionError ? <p>{actionError}</p> : null}
          <button
            type="button"
            className="screenshot__error-close"
            aria-label="Close screenshot overlay (Esc)"
            title="Close (Esc)"
            onClick={() => void handleCancel()}
          >
            Close
          </button>
        </section>
      </main>
    )
  }

  const selection = history.present.selection

  return (
    <main
      className={`screenshot ${isAdjusting ? 'screenshot--adjusting' : ''}`}
      data-testid="screenshot-surface"
      onContextMenu={(event) => event.preventDefault()}
    >
      <canvas
        ref={frameCanvasRef}
        className="screenshot__frame"
        aria-hidden="true"
      />
      <canvas
        ref={stageCanvasRef}
        className="screenshot__stage"
        data-testid="screenshot-stage"
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onLostPointerCapture={handleLostPointerCapture}
      />

      <div
        ref={badgeRef}
        className="screenshot__dimensions"
        data-testid="screenshot-dimensions"
        aria-live="off"
        hidden={!selection}
      >
        {selection
          ? `${Math.round(selection.width)} × ${Math.round(selection.height)}`
          : ''}
      </div>

      {!frame ? (
        <div className="screenshot__loading" aria-live="polite">
          Capturing screen…
        </div>
      ) : null}

      {textDraft ? (
        <textarea
          ref={textareaRef}
          className="screenshot__text-input"
          data-testid="screenshot-text-input"
          aria-label="Annotation text"
          value={textDraft.value}
          rows={1}
          wrap="off"
          spellCheck={false}
          style={{
            left: `${Math.round(textDraft.x / scale.scaleX)}px`,
            top: `${Math.round(textDraft.y / scale.scaleY)}px`,
            color: textDraft.color,
            fontSize: `${textDraft.fontSize / scale.scaleY}px`,
          }}
          onPointerDown={(event) => {
            event.stopPropagation()
          }}
          onChange={(event) => {
            const nextValue = event.target.value
            setTextDraft((prev) => (prev ? { ...prev, value: nextValue } : null))
          }}
          onBlur={(event) => {
            // Tab moved on to the toolbar. Losing the whole window keeps the draft open.
            if (event.relatedTarget) {
              commitTextDraft()
            }
          }}
          onCompositionStart={() => {
            isComposingRef.current = true
          }}
          onCompositionEnd={() => {
            isComposingRef.current = false
          }}
          onKeyDown={(event) => {
            event.stopPropagation()
            const composing =
              event.nativeEvent.isComposing ||
              isComposingRef.current ||
              event.key === 'Process'

            if (event.key === 'Escape') {
              if (!composing) {
                event.preventDefault()
                setTextDraft(null)
              }
              return
            }

            if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
              event.preventDefault()
              if (!composing) {
                void runExportAction(event.shiftKey ? 'dialog' : 'quick')
              }
              return
            }

            if (event.key === 'Enter' && !event.shiftKey) {
              if (!composing) {
                event.preventDefault()
                commitTextDraft()
              }
            }
          }}
        />
      ) : null}

      {frame && selection ? (
        <ScreenshotToolbar
          selection={selection}
          scale={scale}
          tool={tool}
          color={color}
          strokeSize={strokeSize}
          canUndo={history.past.length > 0}
          canRedo={history.future.length > 0}
          isSubmitting={isSubmitting}
          error={actionError}
          onSelectTool={handleSelectTool}
          onSelectColor={handleSelectColor}
          onSelectStrokeSize={handleSelectStrokeSize}
          onUndo={handleUndo}
          onRedo={handleRedo}
          onCopy={handleCopy}
          onSaveQuick={handleSaveQuick}
          onSaveDialog={handleSaveDialog}
          onCancel={handleCancelClick}
        />
      ) : null}
      {actionError && !selection ? (
        <div className="screenshot__notice" role="alert">
          {actionError}
        </div>
      ) : null}
    </main>
  )
}
