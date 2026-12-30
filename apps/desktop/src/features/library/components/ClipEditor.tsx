import { FileDown, FolderOpen, LoaderCircle, Scissors } from 'lucide-react'
import { type RefObject, useEffect, useState } from 'react'
import { Segmented } from '../../../components/Segmented'
import type { ClipJob, ClipJobControls } from '../../../hooks/use-clip-job'
import { desktopClient } from '../../../services/desktop-client'
import type { ClipDetails, ClipFormat, ClipRange } from '../../../types/clips'
import { formatClipTime, keyFrameBefore } from '../../../utils/clip-time'
import { TrimBar } from './TrimBar'

interface ClipEditorProps {
  clipJob: ClipJobControls
  onRevealRecordingInFolder: (recordingPath: string) => Promise<void>
  recordingPath: string
  videoRef: RefObject<HTMLVideoElement | null>
}

/** A start this close to a key frame looks the same to the user. */
const NOTICEABLE_MS = 100

function filenameFromPath(path: string) {
  return path.split(/[\\/]/).at(-1) ?? path
}

function runningMessage({ progress, recordingPath }: ClipJob, shownPath: string) {
  if (recordingPath !== shownPath) {
    return `${progress ? 'Exporting' : 'Saving a copy of'} ${filenameFromPath(recordingPath)}…`
  }
  if (!progress) {
    return 'Saving a copy…'
  }
  return progress.attempt > 1 ? 'Too large, trying a smaller version…' : 'Exporting…'
}

/** Shows nothing for videos that cannot be edited on this computer. */
export function ClipEditor({
  clipJob,
  onRevealRecordingInFolder,
  recordingPath,
  videoRef,
}: ClipEditorProps) {
  const [details, setDetails] = useState<ClipDetails | null>(null)
  const [format, setFormat] = useState<ClipFormat>('mp4')
  const [range, setRange] = useState<ClipRange>({ startMs: 0, endMs: 0 })

  useEffect(() => {
    let isDisposed = false
    desktopClient
      .getClipDetails(recordingPath)
      .then((loaded) => {
        if (!isDisposed && loaded && loaded.lengthMs > 0) {
          setDetails(loaded)
          setFormat(loaded.formats[0] ?? 'mp4')
          setRange({ startMs: 0, endMs: loaded.lengthMs })
        }
      })
      .catch((error: unknown) => {
        console.error('[clip-editor] unable to read the video', error)
      })
    return () => {
      isDisposed = true
    }
  }, [recordingPath])

  if (!details) {
    return null
  }

  const { job } = clipJob
  const isRunning = job?.status === 'running'
  const ownJob = job?.recordingPath === recordingPath ? job : null
  const isWholeVideo = range.startMs === 0 && range.endMs === details.lengthMs
  const copyStartMs = keyFrameBefore(details.keyFramesMs, range.startMs)

  function changeRange(next: ClipRange, moved: 'start' | 'end') {
    setRange(next)
    const video = videoRef.current
    if (video) {
      video.pause()
      // The last frame is shown until the end, not at it.
      video.currentTime = (moved === 'start' ? next.startMs : Math.max(next.endMs - 50, 0)) / 1000
    }
  }

  return (
    <section aria-label="Trim and export" className="clip-editor">
      <TrimBar
        disabled={isRunning}
        lengthMs={details.lengthMs}
        onChange={changeRange}
        range={range}
      />

      <div className="clip-editor__row">
        <div className="clip-editor__summary">
          <strong data-testid="clip-range">
            {formatClipTime(range.startMs)} – {formatClipTime(range.endMs)}
          </strong>
          <p className="row__note">
            {isWholeVideo
              ? 'Drag the ends to cut the start or the end off.'
              : range.startMs - copyStartMs >= NOTICEABLE_MS
                ? `The trimmed copy starts at ${formatClipTime(copyStartMs)}, the closest point that keeps full quality.`
                : 'The original stays as it is.'}
          </p>
        </div>
        <button
          className="button button--secondary"
          disabled={isWholeVideo || isRunning}
          onClick={() => void clipJob.trim(recordingPath, range)}
          type="button"
        >
          <Scissors aria-hidden="true" size={16} strokeWidth={1.9} />
          Save trimmed copy
        </button>
      </div>

      {details.formats.length > 0 ? (
        <div className="clip-editor__row">
          <Segmented
            ariaLabel="Export format"
            onChange={setFormat}
            options={details.formats.map((value) => ({ value, label: value.toUpperCase() }))}
            value={format}
          />
          <p className="clip-editor__message">
            {format === 'gif'
              ? 'GIF files have no sound.'
              : 'Small enough to attach to an issue.'}
          </p>
          <button
            className="button button--secondary"
            disabled={isRunning}
            onClick={() => void clipJob.exportClip(recordingPath, range, format)}
            type="button"
          >
            <FileDown aria-hidden="true" size={16} strokeWidth={1.9} />
            Export under 10 MB
          </button>
        </div>
      ) : null}

      {isRunning ? (
        <div className="clip-editor__row">
          {job.progress ? null : (
            <LoaderCircle
              aria-hidden="true"
              className="clip-editor__spinner"
              size={16}
              strokeWidth={1.9}
            />
          )}
          <div className="clip-editor__progress">
            <p className="clip-editor__message">
              <span role="status">{runningMessage(job, recordingPath)}</span>
              {job.progress ? ` ${job.progress.percent}%` : null}
            </p>
            {job.progress ? (
              <div
                aria-label="Export progress"
                aria-valuemax={100}
                aria-valuemin={0}
                aria-valuenow={job.progress.percent}
                className="clip-editor__bar"
                role="progressbar"
              >
                <span style={{ transform: `scaleX(${job.progress.percent / 100})` }} />
              </div>
            ) : null}
          </div>
          <button
            className="button button--secondary button--small"
            disabled={job.isCancelling}
            onClick={clipJob.cancel}
            type="button"
          >
            Cancel
          </button>
        </div>
      ) : null}

      {ownJob?.clip ? (
        <div className="clip-editor__row" role="status">
          <p className="clip-editor__message">
            Saved {filenameFromPath(ownJob.clip.recordingPath)}, from{' '}
            {formatClipTime(ownJob.clip.startMs)} to {formatClipTime(ownJob.clip.endMs)}.
          </p>
          <button
            className="button button--secondary button--small"
            onClick={() => {
              if (ownJob.clip) {
                void onRevealRecordingInFolder(ownJob.clip.recordingPath)
              }
            }}
            type="button"
          >
            <FolderOpen aria-hidden="true" size={15} strokeWidth={1.9} />
            Show in folder
          </button>
        </div>
      ) : null}

      {ownJob?.error ? (
        <div className="notice notice--danger" role="alert">
          <p>{ownJob.error}</p>
        </div>
      ) : null}
    </section>
  )
}
