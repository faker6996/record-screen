import { useCallback, useEffect, useState } from 'react'
import { desktopClient } from '../services/desktop-client'
import type { ClipFormat, ClipProgress, ClipRange, SavedClip } from '../types/clips'
import { errorMessage } from '../utils/error-message'

export interface ClipJob {
  /** The recording that is copied from. */
  recordingPath: string
  status: 'running' | 'done' | 'failed'
  isCancelling: boolean
  /** Only for exports. Saving a trimmed copy takes no time worth measuring. */
  progress: ClipProgress | null
  clip: SavedClip | null
  error: string | null
}

/**
 * The one copy that is being saved, or was saved last. Lives above the Recent page, so that a job
 * goes on while the user looks at something else.
 */
export function useClipJob() {
  const [job, setJob] = useState<ClipJob | null>(null)

  useEffect(() => {
    let isDisposed = false
    let unsubscribe: (() => void) | null = null
    void desktopClient
      .subscribeClipProgress((progress) => {
        setJob((current) => (current?.status === 'running' ? { ...current, progress } : current))
      })
      .then((stop) => {
        if (isDisposed) {
          stop()
        } else {
          unsubscribe = stop
        }
      })
    return () => {
      isDisposed = true
      unsubscribe?.()
    }
  }, [])

  const run = useCallback(
    async (
      recordingPath: string,
      progress: ClipProgress | null,
      save: () => Promise<SavedClip | null>,
    ) => {
      const base = { recordingPath, isCancelling: false, progress: null, clip: null, error: null }
      setJob({ ...base, status: 'running', progress })
      try {
        const clip = await save()
        setJob(clip ? { ...base, status: 'done', clip } : null)
      } catch (error) {
        setJob({
          ...base,
          status: 'failed',
          error: errorMessage(error, 'Unable to save the copy.'),
        })
      }
    },
    [],
  )

  const trim = useCallback(
    (recordingPath: string, range: ClipRange) =>
      run(recordingPath, null, () => desktopClient.trimRecording(recordingPath, range)),
    [run],
  )

  const exportClip = useCallback(
    (recordingPath: string, range: ClipRange, format: ClipFormat) =>
      run(recordingPath, { percent: 0, attempt: 1 }, () =>
        desktopClient.exportRecording(recordingPath, range, format),
      ),
    [run],
  )

  const cancel = useCallback(() => {
    setJob((current) =>
      current?.status === 'running' ? { ...current, isCancelling: true } : current,
    )
    void desktopClient.cancelClipJob()
  }, [])

  return { job, trim, exportClip, cancel }
}

export type ClipJobControls = ReturnType<typeof useClipJob>
