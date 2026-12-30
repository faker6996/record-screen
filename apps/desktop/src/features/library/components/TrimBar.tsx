import type { CSSProperties, KeyboardEvent } from 'react'
import type { ClipRange } from '../../../types/clips'
import { formatClipTime } from '../../../utils/clip-time'

interface TrimBarProps {
  disabled: boolean
  lengthMs: number
  onChange: (range: ClipRange, moved: 'start' | 'end') => void
  range: ClipRange
}

const MIN_LENGTH_MS = 500
const STEP_MS = 100
const LARGE_STEP_MS = 1_000

const KEY_STEPS: Partial<Record<string, number>> = {
  ArrowLeft: -STEP_MS,
  ArrowDown: -STEP_MS,
  ArrowRight: STEP_MS,
  ArrowUp: STEP_MS,
  PageDown: -LARGE_STEP_MS,
  PageUp: LARGE_STEP_MS,
  Home: -Infinity,
  End: Infinity,
}

/** Two sliders on one track: where the copy starts and where it ends. */
export function TrimBar({ disabled, lengthMs, onChange, range }: TrimBarProps) {
  const minLengthMs = Math.min(MIN_LENGTH_MS, lengthMs)

  function moveTo(moved: 'start' | 'end', time: number) {
    const next =
      moved === 'start'
        ? { ...range, startMs: Math.min(Math.max(time, 0), range.endMs - minLengthMs) }
        : { ...range, endMs: Math.max(Math.min(time, lengthMs), range.startMs + minLengthMs) }
    onChange(next, moved)
  }

  function renderHandle(moved: 'start' | 'end', label: string, value: number) {
    return (
      <input
        aria-label={label}
        aria-valuetext={formatClipTime(value)}
        className={`trim-bar__handle trim-bar__handle--${moved}`}
        disabled={disabled}
        max={lengthMs}
        min={0}
        onChange={(event) => moveTo(moved, Number(event.target.value))}
        onKeyDown={(event: KeyboardEvent<HTMLInputElement>) => {
          const step = KEY_STEPS[event.key]
          if (step !== undefined) {
            event.preventDefault()
            moveTo(moved, value + (event.shiftKey ? Math.sign(step) * LARGE_STEP_MS : step))
          }
        }}
        step={1}
        type="range"
        value={value}
      />
    )
  }

  const style = {
    '--trim-start': range.startMs / lengthMs,
    '--trim-end': range.endMs / lengthMs,
  } as CSSProperties

  return (
    <div className="trim-bar" style={style}>
      <div aria-hidden="true" className="trim-bar__track" />
      <div aria-hidden="true" className="trim-bar__selection" />
      {renderHandle('start', 'Start of the clip', range.startMs)}
      {renderHandle('end', 'End of the clip', range.endMs)}
    </div>
  )
}
