import { useCallback, useState } from 'react'
import { desktopClient } from '../services/desktop-client'
import type { ClipRange, SavedClip } from '../types/clips'
import { errorMessage } from '../utils/error-message'

export interface ClipJob {
  /** The recording that is copied from. */
  recordingPath: string
  status: 'running' | 'done' | 'failed'
  isCancelling: boolean
  clip: SavedClip | null
  error: string | null
}

/**
 * The one copy that is being saved, or was saved last. Lives above the Recent page, so that a job
 * goes on while the user looks at something else.
 */
export function useClipJob() {
  const [job, setJob] = useState<ClipJob | null>(null)

  const run = useCallback(
    async (recordingPath: string, save: () => Promise<SavedClip | null>) => {
      const base = { recordingPath, isCancelling: false, clip: null, error: null }
      setJob({ ...base, status: 'running' })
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
      run(recordingPath, () => desktopClient.trimRecording(recordingPath, range)),
    [run],
  )

  const cancel = useCallback(() => {
    setJob((current) =>
      current?.status === 'running' ? { ...current, isCancelling: true } : current,
    )
    void desktopClient.cancelClipJob()
  }, [])

  return { job, trim, cancel }
}

export type ClipJobControls = ReturnType<typeof useClipJob>
