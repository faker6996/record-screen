import { Circle, GripVertical, LoaderCircle, Mic, MicOff, Pause, Play, Square } from 'lucide-react'
import type { PointerEvent as ReactPointerEvent } from 'react'
import { useEffect, useState } from 'react'
import { desktopClient } from '../../../services/desktop-client'
import type { RecorderSnapshot } from '../../../types/desktop'

interface HudSurfaceProps {
  onPauseResume: () => Promise<void>
  onToggleMicrophone: () => Promise<void>
  onToggleRecording: () => Promise<void>
  recorder: RecorderSnapshot
}

function parseElapsedSeconds(label: string, status: RecorderSnapshot['status']) {
  if (status === 'idle') {
    return 0
  }

  const normalized = label.replace(/^(Paused at|Finalizing)\s+/i, '').trim()
  const parts = normalized
    .split(':')
    .map((part) => Number.parseInt(part, 10))
    .filter((part) => Number.isFinite(part))

  if (parts.length === 3) {
    return parts[0] * 3600 + parts[1] * 60 + parts[2]
  }

  if (parts.length === 2) {
    return parts[0] * 60 + parts[1]
  }

  return 0
}

function formatHudTime(totalSeconds: number) {
  const hours = Math.floor(totalSeconds / 3600)
  const minutes = Math.floor((totalSeconds % 3600) / 60)
  const seconds = totalSeconds % 60

  return [hours, minutes, seconds]
    .map((value) => value.toString().padStart(2, '0'))
    .join(':')
}

function HudElapsed({
  initialElapsedSeconds,
  status,
}: {
  initialElapsedSeconds: number
  status: RecorderSnapshot['status']
}) {
  const [displayElapsedSeconds, setDisplayElapsedSeconds] = useState(
    initialElapsedSeconds,
  )

  useEffect(() => {
    setDisplayElapsedSeconds(initialElapsedSeconds)
  }, [initialElapsedSeconds])

  useEffect(() => {
    if (status !== 'recording') {
      return
    }

    const timer = window.setInterval(() => {
      setDisplayElapsedSeconds((current) => current + 1)
    }, 1000)

    return () => {
      window.clearInterval(timer)
    }
  }, [status])

  return <strong>{formatHudTime(displayElapsedSeconds)}</strong>
}

export function HudSurface({
  onPauseResume,
  onToggleMicrophone,
  onToggleRecording,
  recorder,
}: HudSurfaceProps) {
  const isIdle = recorder.status === 'idle'
  const isPaused = recorder.status === 'paused'
  const isFinalizing = recorder.status === 'finalizing'
  const isPreparingRecording =
    recorder.status === 'recording' &&
    !recorder.canPause &&
    recorder.activeEncoderLabel === null &&
    recorder.pauseNote?.includes('preparing the native capture session') === true
  const pauseDisabled = isIdle || isFinalizing || !recorder.canPause
  const parsedElapsedSeconds = parseElapsedSeconds(recorder.elapsedLabel, recorder.status)

  function handleHudPointerDown(event: ReactPointerEvent<HTMLElement>) {
    if (event.button !== 0) {
      return
    }

    const target = event.target as HTMLElement | null
    if (target?.closest('button')) {
      return
    }

    event.preventDefault()
    void desktopClient.startHudDrag()
  }

  return (
    <main className="hud">
      <section className="hud__card" onPointerDown={handleHudPointerDown}>
        <div
          className="hud__elapsed hud__drag-region"
          data-tauri-drag-region
          title="Drag HUD"
        >
          <span className={`hud__dot hud__dot--${isPreparingRecording ? 'starting' : recorder.status}`} />
          {isPreparingRecording ? (
            <strong className="hud__loading">
              <LoaderCircle aria-hidden="true" className="hud__loading-spinner" />
              <span>Preparing…</span>
            </strong>
          ) : (
            <HudElapsed
              initialElapsedSeconds={parsedElapsedSeconds}
              status={recorder.status}
              key={`${recorder.activeOutputPath ?? 'idle'}:${recorder.status}:${recorder.elapsedLabel}`}
            />
          )}
        </div>

        <div className="hud__controls">
          <button
            aria-label={recorder.status === 'paused' ? 'Resume recording' : 'Pause recording'}
            aria-pressed={isPaused}
            className={`hud__button ${
              isPaused ? 'hud__button--active' : ''
            }`}
            disabled={pauseDisabled}
            onClick={() => void onPauseResume()}
            title={
              pauseDisabled
                ? recorder.pauseNote ?? 'Pause is unavailable'
                : recorder.status === 'paused'
                  ? 'Resume'
                  : 'Pause'
            }
            type="button"
          >
            {isPaused ? (
              <Play aria-hidden="true" size={16} strokeWidth={1.9} />
            ) : (
              <Pause aria-hidden="true" size={16} strokeWidth={1.9} />
            )}
          </button>
          <button
            aria-label={isIdle ? 'Start recording' : 'Stop recording'}
            className="hud__button hud__button--record"
            disabled={isFinalizing}
            onClick={() => void onToggleRecording()}
            title={
              isFinalizing
                ? 'Finalizing recording'
                : isIdle
                  ? 'Start recording'
                  : 'Stop recording'
            }
            type="button"
          >
            {isIdle ? (
              <Circle aria-hidden="true" fill="currentColor" size={12} strokeWidth={0} />
            ) : (
              <Square aria-hidden="true" fill="currentColor" size={12} strokeWidth={0} />
            )}
          </button>
          <button
            aria-label={recorder.micEnabled ? 'Mute microphone' : 'Unmute microphone'}
            aria-pressed={recorder.micEnabled}
            className={`hud__button ${
              recorder.micEnabled ? 'hud__button--active' : ''
            }`}
            disabled={!isIdle}
            onClick={() => void onToggleMicrophone()}
            title={
              !isIdle
                ? 'Microphone selection is locked while recording'
                : recorder.micEnabled
                  ? 'Mute microphone'
                  : 'Unmute microphone'
            }
            type="button"
          >
            {recorder.micEnabled ? (
              <Mic aria-hidden="true" size={16} strokeWidth={1.9} />
            ) : (
              <MicOff aria-hidden="true" size={16} strokeWidth={1.9} />
            )}
          </button>
          <div
            aria-label="Move HUD"
            className="hud__drag-handle"
            role="presentation"
            title="Move HUD"
          >
            <GripVertical aria-hidden="true" size={16} strokeWidth={1.9} />
          </div>
        </div>
      </section>
    </main>
  )
}
