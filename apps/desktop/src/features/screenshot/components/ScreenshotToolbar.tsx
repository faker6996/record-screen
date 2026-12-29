import { memo, useLayoutEffect, useRef, useState, type ReactElement } from 'react'
import {
  ArrowUpRight,
  Circle,
  Copy,
  FolderDown,
  Grid2x2,
  Hash,
  Highlighter,
  Mic,
  MicOff,
  Minus,
  MousePointer2,
  Pencil,
  Redo2,
  Save,
  Square,
  Type,
  Undo2,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react'
import type { RecordingChoices } from '../../../services/screenshot-client'
import { computeToolbarPosition, displayForRect, imageToCssRect } from '../model/geometry'
import {
  ANNOTATION_COLORS,
  STROKE_SIZES,
  type AnnotationColor,
  type Rect,
  type StrokeSize,
  type ToolId,
  type ViewportScale,
} from '../model/types'

interface ToolDescriptor {
  id: ToolId
  label: string
  shortcut: string
  icon: ReactElement
}

const TOOL_ITEMS: ToolDescriptor[] = [
  {
    id: 'select',
    label: 'Select / Move',
    shortcut: 'V',
    icon: <MousePointer2 aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'rect',
    label: 'Rectangle',
    shortcut: 'R',
    icon: <Square aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'ellipse',
    label: 'Ellipse',
    shortcut: 'O',
    icon: <Circle aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'arrow',
    label: 'Arrow',
    shortcut: 'A',
    icon: <ArrowUpRight aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'line',
    label: 'Line',
    shortcut: 'L',
    icon: <Minus aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'pen',
    label: 'Pen',
    shortcut: 'P',
    icon: <Pencil aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'highlighter',
    label: 'Highlighter',
    shortcut: 'H',
    icon: <Highlighter aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'text',
    label: 'Text',
    shortcut: 'T',
    icon: <Type aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'step',
    label: 'Numbered step',
    shortcut: 'N',
    icon: <Hash aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
  {
    id: 'blur',
    label: 'Blur / Pixelate',
    shortcut: 'B',
    icon: <Grid2x2 aria-hidden="true" size={16} strokeWidth={1.9} />,
  },
]

export interface ScreenshotToolbarProps {
  /** The monitors below the overlay, in CSS pixels. */
  displays: Rect[]
  selection: Rect
  scale: ViewportScale
  tool: ToolId
  color: AnnotationColor
  strokeSize: StrokeSize
  canUndo: boolean
  canRedo: boolean
  isSubmitting: boolean
  error: string | null
  onSelectTool: (tool: ToolId) => void
  onSelectColor: (color: AnnotationColor) => void
  onSelectStrokeSize: (size: StrokeSize) => void
  onUndo: () => void
  onRedo: () => void
  onCopy: () => void
  onSaveQuick: () => void
  onSaveDialog: () => void
  /** Null hides the recording controls. */
  recordingChoices: RecordingChoices | null
  onToggleMicrophone: () => void
  onToggleSystemAudio: (enabled: boolean) => void
  onRecord: () => void
  onCancel: () => void
}

export const ScreenshotToolbar = memo(function ScreenshotToolbar({
  displays,
  selection,
  scale,
  tool,
  color,
  strokeSize,
  canUndo,
  canRedo,
  isSubmitting,
  error,
  onSelectTool,
  onSelectColor,
  onSelectStrokeSize,
  onUndo,
  onRedo,
  onCopy,
  onSaveQuick,
  onSaveDialog,
  recordingChoices,
  onToggleMicrophone,
  onToggleSystemAudio,
  onRecord,
  onCancel,
}: ScreenshotToolbarProps) {
  const containerRef = useRef<HTMLDivElement | null>(null)
  const [size, setSize] = useState({ width: 760, height: 48 })

  useLayoutEffect(() => {
    const element = containerRef.current
    if (!element) {
      return
    }
    const updateSize = () => {
      // offset* ignores the enter animation's transform.
      const width = element.offsetWidth
      const height = element.offsetHeight
      if (width > 0 && height > 0) {
        setSize((prev) =>
          prev.width === width && prev.height === height ? prev : { width, height },
        )
      }
    }
    updateSize()
    if (typeof ResizeObserver === 'undefined') {
      return
    }
    const observer = new ResizeObserver(updateSize)
    observer.observe(element)
    return () => observer.disconnect()
  }, [error])

  const cssSelection = imageToCssRect(selection, scale)
  const display = displayForRect(cssSelection, displays)
  const position = computeToolbarPosition(cssSelection, size.width, size.height, display)

  return (
    <div
      ref={containerRef}
      className="screenshot-toolbar"
      data-placement={position.placement}
      data-testid="screenshot-toolbar"
      role="toolbar"
      aria-label="Screenshot annotation tools"
      style={{
        left: `${Math.round(position.left)}px`,
        top: `${Math.round(position.top)}px`,
        maxWidth: `${Math.round(display.width - 16)}px`,
      }}
      onMouseDown={(event) => {
        // Mouse clicks must not take focus: Enter would then press the button instead of copying,
        // and an open text input would lose the caret.
        event.preventDefault()
      }}
    >
      <div className="screenshot-toolbar__row">
        <div className="screenshot-toolbar__group" role="group" aria-label="Drawing tools">
          {TOOL_ITEMS.map((item) => {
            const active = tool === item.id
            const title = `${item.label} (${item.shortcut})`
            return (
              <button
                key={item.id}
                type="button"
                className={`screenshot-toolbar__btn ${
                  active ? 'screenshot-toolbar__btn--active' : ''
                }`}
                aria-label={title}
                aria-pressed={active}
                data-testid={`screenshot-tool-${item.id}`}
                title={title}
                onClick={() => onSelectTool(item.id)}
              >
                {item.icon}
              </button>
            )
          })}
        </div>

        <span className="screenshot-toolbar__divider" aria-hidden="true" />

        <div className="screenshot-toolbar__group" role="group" aria-label="Annotation colors">
          {ANNOTATION_COLORS.map((swatch) => {
            const active = color === swatch.hex
            const label = `Color ${swatch.name}`
            return (
              <button
                key={swatch.hex}
                type="button"
                className={`screenshot-toolbar__swatch ${
                  active ? 'screenshot-toolbar__swatch--active' : ''
                }`}
                aria-label={label}
                aria-pressed={active}
                data-testid={`screenshot-color-${swatch.name.toLowerCase()}`}
                title={label}
                onClick={() => onSelectColor(swatch.hex)}
              >
                <span
                  className="screenshot-toolbar__swatch-dot"
                  style={{ backgroundColor: swatch.hex }}
                />
              </button>
            )
          })}
        </div>

        <span className="screenshot-toolbar__divider" aria-hidden="true" />

        <div className="screenshot-toolbar__group" role="group" aria-label="Stroke sizes">
          {STROKE_SIZES.map((entry) => {
            const active = strokeSize === entry.value
            const label = `Stroke ${entry.label}`
            return (
              <button
                key={entry.value}
                type="button"
                className={`screenshot-toolbar__btn screenshot-toolbar__stroke ${
                  active ? 'screenshot-toolbar__btn--active' : ''
                }`}
                aria-label={label}
                aria-pressed={active}
                data-testid={`screenshot-stroke-${entry.label.toLowerCase()}`}
                title={label}
                onClick={() => onSelectStrokeSize(entry.value)}
              >
                <span
                  className="screenshot-toolbar__stroke-dot"
                  style={{
                    width: `${entry.value + 4}px`,
                    height: `${entry.value + 4}px`,
                  }}
                />
              </button>
            )
          })}
        </div>

        <span className="screenshot-toolbar__divider" aria-hidden="true" />

        <div className="screenshot-toolbar__group" role="group" aria-label="History">
          <button
            type="button"
            className="screenshot-toolbar__btn"
            aria-label="Undo (Ctrl+Z)"
            title="Undo (Ctrl+Z)"
            data-testid="screenshot-undo"
            disabled={!canUndo || isSubmitting}
            onClick={onUndo}
          >
            <Undo2 aria-hidden="true" size={16} strokeWidth={1.9} />
          </button>
          <button
            type="button"
            className="screenshot-toolbar__btn"
            aria-label="Redo (Ctrl+Shift+Z)"
            title="Redo (Ctrl+Shift+Z)"
            data-testid="screenshot-redo"
            disabled={!canRedo || isSubmitting}
            onClick={onRedo}
          >
            <Redo2 aria-hidden="true" size={16} strokeWidth={1.9} />
          </button>
        </div>

        <span className="screenshot-toolbar__divider" aria-hidden="true" />

        <div className="screenshot-toolbar__group" role="group" aria-label="Export actions">
          <button
            type="button"
            className="screenshot-toolbar__btn screenshot-toolbar__btn--primary"
            aria-label="Copy (Enter)"
            title="Copy (Enter / Ctrl+C)"
            data-testid="screenshot-copy"
            disabled={isSubmitting}
            onClick={onCopy}
          >
            <Copy aria-hidden="true" size={16} strokeWidth={1.9} />
          </button>
          <button
            type="button"
            className="screenshot-toolbar__btn"
            aria-label="Save (Ctrl+S)"
            title="Save (Ctrl+S)"
            data-testid="screenshot-save"
            disabled={isSubmitting}
            onClick={onSaveQuick}
          >
            <Save aria-hidden="true" size={16} strokeWidth={1.9} />
          </button>
          <button
            type="button"
            className="screenshot-toolbar__btn"
            aria-label="Save as (Ctrl+Shift+S)"
            title="Save as (Ctrl+Shift+S)"
            data-testid="screenshot-save-as"
            disabled={isSubmitting}
            onClick={onSaveDialog}
          >
            <FolderDown aria-hidden="true" size={16} strokeWidth={1.9} />
          </button>
        </div>

        <span className="screenshot-toolbar__divider" aria-hidden="true" />

        {recordingChoices ? (
          <RecordingControls
            choices={recordingChoices}
            isSubmitting={isSubmitting}
            onToggleMicrophone={onToggleMicrophone}
            onToggleSystemAudio={onToggleSystemAudio}
            onRecord={onRecord}
          />
        ) : null}

        <div className="screenshot-toolbar__group">
          <button
            type="button"
            className="screenshot-toolbar__btn screenshot-toolbar__btn--danger"
            aria-label="Cancel (Esc)"
            title="Cancel (Esc)"
            data-testid="screenshot-cancel"
            disabled={isSubmitting}
            onClick={onCancel}
          >
            <X aria-hidden="true" size={16} strokeWidth={1.9} />
          </button>
        </div>
      </div>

      {error ? (
        <div
          className="screenshot-toolbar__error"
          role="alert"
          data-testid="screenshot-action-error"
        >
          {error}
        </div>
      ) : null}
    </div>
  )
})

interface RecordingControlsProps {
  choices: RecordingChoices
  isSubmitting: boolean
  onToggleMicrophone: () => void
  onToggleSystemAudio: (enabled: boolean) => void
  onRecord: () => void
}

function RecordingControls({
  choices,
  isSubmitting,
  onToggleMicrophone,
  onToggleSystemAudio,
  onRecord,
}: RecordingControlsProps) {
  const { micEnabled, systemAudioEnabled, supportsSystemAudio } = choices
  const MicrophoneIcon = micEnabled ? Mic : MicOff
  const SystemAudioIcon = systemAudioEnabled ? Volume2 : VolumeX
  return (
    <>
      <div className="screenshot-toolbar__group" role="group" aria-label="Record a video">
        <button
          type="button"
          className={`screenshot-toolbar__btn ${
            micEnabled ? 'screenshot-toolbar__btn--active' : ''
          }`}
          aria-label="Record the microphone"
          aria-pressed={micEnabled}
          title={micEnabled ? 'Microphone: on' : 'Microphone: off'}
          data-testid="screenshot-record-microphone"
          disabled={isSubmitting}
          onClick={onToggleMicrophone}
        >
          <MicrophoneIcon aria-hidden="true" size={16} strokeWidth={1.9} />
        </button>
        {supportsSystemAudio ? (
          <button
            type="button"
            className={`screenshot-toolbar__btn ${
              systemAudioEnabled ? 'screenshot-toolbar__btn--active' : ''
            }`}
            aria-label="Record the system audio"
            aria-pressed={systemAudioEnabled}
            title={systemAudioEnabled ? 'System audio: on' : 'System audio: off'}
            data-testid="screenshot-record-system-audio"
            disabled={isSubmitting}
            onClick={() => onToggleSystemAudio(!systemAudioEnabled)}
          >
            <SystemAudioIcon aria-hidden="true" size={16} strokeWidth={1.9} />
          </button>
        ) : null}
        <button
          type="button"
          className="screenshot-toolbar__btn screenshot-toolbar__btn--record"
          title="Record a video of this region"
          data-testid="screenshot-record"
          disabled={isSubmitting}
          onClick={onRecord}
        >
          <span className="screenshot-toolbar__record-dot" aria-hidden="true" />
          Record
        </button>
      </div>

      <span className="screenshot-toolbar__divider" aria-hidden="true" />
    </>
  )
}
