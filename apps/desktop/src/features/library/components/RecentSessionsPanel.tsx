import {
  AlertCircle,
  Bug,
  Check,
  Download,
  FileVideo,
  FolderOpen,
  LoaderCircle,
  Play,
  Trash2,
  X,
} from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import type { ClipJobControls } from '../../../hooks/use-clip-job'
import { desktopClient } from '../../../services/desktop-client'
import type { SessionSummary } from '../../../types/desktop'
import { errorMessage } from '../../../utils/error-message'
import { BugReportDialog } from './BugReportDialog'
import { ClipEditor } from './ClipEditor'

interface RecentSessionsPanelProps {
  clipJob: ClipJobControls
  onTrashRecordings: (recordingPaths: string[]) => Promise<void>
  onOpenRecording: (recordingPath: string) => Promise<void>
  onRevealRecordingInFolder: (recordingPath: string) => Promise<void>
  onSaveRecordingCopy: (recordingPath: string) => Promise<void>
  sessions: SessionSummary[]
}

interface PendingDeleteDialog {
  mode: 'single' | 'selected' | 'all'
  recordingPaths: string[]
  message: string
}

function filenameFromPath(location: string) {
  return location.split(/[\\/]/).filter(Boolean).at(-1) ?? location
}

function canPreviewInApp(location: string) {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window && !location.startsWith('~/')
}

export function RecentSessionsPanel({
  clipJob,
  onTrashRecordings,
  onOpenRecording,
  onRevealRecordingInFolder,
  onSaveRecordingCopy,
  sessions,
}: RecentSessionsPanelProps) {
  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(null)
  const [selectedSessionIds, setSelectedSessionIds] = useState<string[]>([])
  const [playbackSource, setPlaybackSource] = useState<string | null>(null)
  const [previewState, setPreviewState] = useState<'idle' | 'loading' | 'ready' | 'error'>('idle')
  const [isPlaying, setIsPlaying] = useState(false)
  const [previewErrorDetail, setPreviewErrorDetail] = useState<string | null>(null)
  const [isDeleting, setIsDeleting] = useState(false)
  const [pendingDelete, setPendingDelete] = useState<PendingDeleteDialog | null>(null)
  const [isReportOpen, setIsReportOpen] = useState(false)
  const videoRef = useRef<HTMLVideoElement | null>(null)
  const previewRequestRef = useRef(0)

  const selectedSession =
    sessions.find((session) => session.id === selectedSessionId) ?? null

  useEffect(() => {
    setSelectedSessionIds((current) =>
      current.filter((sessionId) => sessions.some((session) => session.id === sessionId)),
    )

    if (selectedSessionId && !sessions.some((session) => session.id === selectedSessionId)) {
      previewRequestRef.current += 1
      setSelectedSessionId(null)
      setPlaybackSource(null)
      setPreviewState('idle')
      setIsPlaying(false)
      setPreviewErrorDetail(null)
      setIsReportOpen(false)
    }
  }, [selectedSessionId, sessions])

  async function openPreview(session: SessionSummary) {
    const canPreview = canPreviewInApp(session.location)
    const requestId = previewRequestRef.current + 1
    previewRequestRef.current = requestId

    setSelectedSessionId(session.id)
    setPlaybackSource(null)
    setIsPlaying(false)
    setPreviewErrorDetail(null)
    setPreviewState(canPreview ? 'loading' : 'idle')

    if (!canPreview) {
      return
    }

    try {
      const previewUrl = await desktopClient.getRecordingPreviewUrl(session.location)
      if (previewRequestRef.current !== requestId) {
        return
      }
      if (!previewUrl) {
        setPreviewState('idle')
        return
      }
      setPlaybackSource(previewUrl)
    } catch (error) {
      if (previewRequestRef.current !== requestId) {
        return
      }
      const detail =
        errorMessage(error, 'Unable to prepare embedded playback.')
      setPreviewState('error')
      setPreviewErrorDetail(detail)
      console.error('[recent-preview] unable to prepare preview url', {
        location: session.location,
        detail,
      })
    }
  }

  function closePreview() {
    previewRequestRef.current += 1
    setSelectedSessionId(null)
    setPlaybackSource(null)
    setPreviewState('idle')
    setIsPlaying(false)
    setPreviewErrorDetail(null)
    setIsReportOpen(false)
  }

  async function startPreview() {
    const video = videoRef.current
    if (!video) {
      return
    }

    try {
      await video.play()
      setIsPlaying(true)
      setPreviewErrorDetail(null)
    } catch {
      setPreviewState('error')
      setPreviewErrorDetail('The embedded webview rejected playback.')
      console.error('[recent-preview] play() rejected', {
        currentSrc: video.currentSrc,
        networkState: video.networkState,
        readyState: video.readyState,
      })
    }
  }

  function toggleSessionSelection(sessionId: string) {
    setSelectedSessionIds((current) =>
      current.includes(sessionId)
        ? current.filter((item) => item !== sessionId)
        : [...current, sessionId],
    )
  }

  function toggleSelectAll() {
    if (selectedSessionIds.length === sessions.length) {
      setSelectedSessionIds([])
      return
    }

    setSelectedSessionIds(sessions.map((session) => session.id))
  }

  function requestTrash(recordingPaths: string[], mode: 'single' | 'selected' | 'all') {
    if (recordingPaths.length === 0 || isDeleting) {
      return
    }

    const message =
      mode === 'single'
        ? 'Move this recording to Trash?'
        : recordingPaths.length === 1
          ? 'Move 1 recording to Trash?'
          : mode === 'selected'
            ? `Move ${recordingPaths.length} selected recordings to Trash?`
            : `Move all ${recordingPaths.length} recordings to Trash?`

    setPendingDelete({
      mode,
      recordingPaths,
      message,
    })
  }

  async function confirmTrash() {
    if (!pendingDelete || isDeleting) {
      return
    }

    setIsDeleting(true)

    try {
      await onTrashRecordings(pendingDelete.recordingPaths)
      setSelectedSessionIds((current) =>
        current.filter((sessionId) => {
          const session = sessions.find((item) => item.id === sessionId)
          return session ? !pendingDelete.recordingPaths.includes(session.location) : false
        }),
      )

      if (selectedSession && pendingDelete.recordingPaths.includes(selectedSession.location)) {
        closePreview()
      }

      setPendingDelete(null)
    } finally {
      setIsDeleting(false)
    }
  }

  useEffect(() => {
    if (!selectedSessionId && !pendingDelete) {
      return
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key !== 'Escape') {
        return
      }

      if (pendingDelete) {
        if (!isDeleting) {
          setPendingDelete(null)
        }
        return
      }

      if (isReportOpen) {
        setIsReportOpen(false)
        return
      }

      if (selectedSessionId) {
        closePreview()
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => {
      window.removeEventListener('keydown', handleKeyDown)
    }
  }, [isDeleting, isReportOpen, pendingDelete, selectedSessionId])

  return (
    <section className="sessions-panel">
      {sessions.length > 0 ? (
        <div className="sessions-panel__header">
          <p className="sessions-panel__count">
            {selectedSessionIds.length > 0
              ? `${selectedSessionIds.length} of ${sessions.length} selected`
              : `${sessions.length} recording${sessions.length === 1 ? '' : 's'}`}
          </p>
          <div className="sessions-panel__bulk-actions">
            <button
              className="button button--ghost button--small"
              onClick={toggleSelectAll}
              type="button"
            >
              {selectedSessionIds.length === sessions.length ? 'Clear selection' : 'Select all'}
            </button>
            <button
              className="button button--ghost button--small sessions-panel__danger"
              disabled={selectedSessionIds.length === 0 || isDeleting}
              onClick={() => {
                const selectedPaths = sessions
                  .filter((session) => selectedSessionIds.includes(session.id))
                  .map((session) => session.location)
                requestTrash(selectedPaths, 'selected')
              }}
              type="button"
            >
              Delete selected
            </button>
            <button
              className="button button--ghost button--small sessions-panel__danger"
              disabled={isDeleting}
              onClick={() => {
                requestTrash(
                  sessions.map((session) => session.location),
                  'all',
                )
              }}
              type="button"
            >
              Delete all
            </button>
          </div>
        </div>
      ) : null}

      {sessions.length === 0 ? (
        <div className="sessions-panel__empty">
          <FileVideo aria-hidden="true" size={26} strokeWidth={1.7} />
          <strong>No recordings yet</strong>
          <p>Record something and the file will be listed here.</p>
        </div>
      ) : (
        <div className="row-list">
          {sessions.map((session) => {
            const filename = filenameFromPath(session.location)
            const isSelected = selectedSessionIds.includes(session.id)

            return (
              <article
                className={`row sessions-panel__row ${
                  isSelected ? 'sessions-panel__row--selected' : ''
                }`}
                key={session.id}
              >
                <label className="sessions-panel__checkbox">
                  <input
                    aria-label={`Select ${filename}`}
                    checked={isSelected}
                    onChange={() => {
                      toggleSessionSelection(session.id)
                    }}
                    type="checkbox"
                  />
                  <span aria-hidden="true" className="sessions-panel__checkbox-ui">
                    <Check size={13} strokeWidth={3} />
                  </span>
                </label>

                <button
                  className="sessions-panel__row-main"
                  onClick={() => {
                    void openPreview(session)
                  }}
                  title={session.location}
                  type="button"
                >
                  <strong>{filename}</strong>
                  <span className="sessions-panel__date">{session.startedAt}</span>
                  <span className="sessions-panel__size">{session.sizeLabel}</span>
                </button>

                <div className="sessions-panel__row-actions">
                  <button
                    aria-label={`Open folder for ${filename}`}
                    className="icon-button"
                    onClick={() => void onRevealRecordingInFolder(session.location)}
                    title="Open folder"
                    type="button"
                  >
                    <FolderOpen aria-hidden="true" size={17} strokeWidth={1.8} />
                  </button>
                  <button
                    aria-label={`Save ${filename} as`}
                    className="icon-button"
                    onClick={() => void onSaveRecordingCopy(session.location)}
                    title="Save as"
                    type="button"
                  >
                    <Download aria-hidden="true" size={17} strokeWidth={1.8} />
                  </button>
                  <button
                    aria-label={`Move ${filename} to Trash`}
                    className="icon-button sessions-panel__danger"
                    disabled={isDeleting}
                    onClick={() => {
                      requestTrash([session.location], 'single')
                    }}
                    title="Move to Trash"
                    type="button"
                  >
                    <Trash2 aria-hidden="true" size={17} strokeWidth={1.8} />
                  </button>
                </div>
              </article>
            )
          })}
        </div>
      )}

      {selectedSession ? (
        <div
          className="sessions-panel__viewer-backdrop"
          onClick={(event) => {
            if (event.target === event.currentTarget) {
              closePreview()
            }
          }}
          role="presentation"
        >
          <section
            aria-label={`Preview ${filenameFromPath(selectedSession.location)}`}
            aria-modal="true"
            className="sessions-panel__viewer"
            role="dialog"
          >
            <div className="sessions-panel__viewer-header">
              <div className="sessions-panel__viewer-title">
                <strong>{filenameFromPath(selectedSession.location)}</strong>
                <p>
                  {selectedSession.startedAt} · {selectedSession.sizeLabel}
                </p>
              </div>

              <button
                aria-label="Close preview"
                className="icon-button"
                onClick={() => {
                  closePreview()
                }}
                type="button"
              >
                <X aria-hidden="true" size={16} strokeWidth={1.9} />
              </button>
            </div>

            <div className="sessions-panel__viewer-stage">
              {playbackSource ? (
                <div className="sessions-panel__video-shell">
                  <video
                    className="sessions-panel__video"
                    controls
                    onCanPlay={() => {
                      setPreviewState('ready')
                      setPreviewErrorDetail(null)
                    }}
                    onError={(event) => {
                      const mediaError = event.currentTarget.error
                      const detail = mediaError
                        ? `Media error code ${mediaError.code}`
                        : 'Unknown media playback error'
                      setPreviewState('error')
                      setIsPlaying(false)
                      setPreviewErrorDetail(detail)
                      console.error('[recent-preview] media error', {
                        detail,
                        currentSrc: event.currentTarget.currentSrc,
                        networkState: event.currentTarget.networkState,
                        readyState: event.currentTarget.readyState,
                      })
                    }}
                    onPause={() => {
                      setIsPlaying(false)
                    }}
                    onPlay={() => {
                      setIsPlaying(true)
                    }}
                    playsInline
                    preload="metadata"
                    ref={videoRef}
                    src={playbackSource}
                  />

                  {!isPlaying && previewState !== 'error' ? (
                    <button
                      className="sessions-panel__video-overlay"
                      onClick={() => {
                        void startPreview()
                      }}
                      type="button"
                    >
                      {previewState === 'loading' ? (
                        <>
                          <LoaderCircle
                            aria-hidden="true"
                            className="sessions-panel__spinner"
                            size={24}
                            strokeWidth={1.9}
                          />
                          Loading preview
                        </>
                      ) : (
                        <>
                          <Play aria-hidden="true" size={22} strokeWidth={1.9} />
                          Play preview
                        </>
                      )}
                    </button>
                  ) : null}

                  {previewState === 'error' ? (
                    <div className="sessions-panel__video-error">
                      <AlertCircle aria-hidden="true" size={26} strokeWidth={1.9} />
                      <strong>Preview failed</strong>
                      <p>
                        {previewErrorDetail ?? 'Open the clip externally or open its folder.'}
                      </p>
                    </div>
                  ) : null}
                </div>
              ) : (
                <div className="sessions-panel__viewer-empty">
                  {previewState === 'error' ? (
                    <AlertCircle aria-hidden="true" size={26} strokeWidth={1.9} />
                  ) : (
                    <Play aria-hidden="true" size={26} strokeWidth={1.9} />
                  )}
                  <strong>
                    {previewState === 'loading'
                      ? 'Preparing preview'
                      : previewState === 'error'
                        ? 'Preview failed'
                        : 'Preview unavailable here'}
                  </strong>
                  <p>
                    {previewState === 'loading'
                      ? 'Loading the clip into the embedded player.'
                      : previewErrorDetail ?? 'Open the clip externally or open its folder.'}
                  </p>
                </div>
              )}
            </div>

            <ClipEditor
              clipJob={clipJob}
              key={selectedSession.location}
              onRevealRecordingInFolder={onRevealRecordingInFolder}
              recordingPath={selectedSession.location}
              videoRef={videoRef}
            />

            <div className="sessions-panel__viewer-actions">
              <button
                className="button button--ghost sessions-panel__danger sessions-panel__viewer-trash"
                disabled={isDeleting}
                onClick={() => {
                  requestTrash([selectedSession.location], 'single')
                }}
                type="button"
              >
                <Trash2 aria-hidden="true" size={16} strokeWidth={1.9} />
                Move to Trash
              </button>
              <button
                className="button button--secondary"
                onClick={() => void onSaveRecordingCopy(selectedSession.location)}
                type="button"
              >
                <Download aria-hidden="true" size={16} strokeWidth={1.9} />
                Save As
              </button>
              <button
                className="button button--secondary"
                onClick={() => void onOpenRecording(selectedSession.location)}
                type="button"
              >
                <Play aria-hidden="true" size={16} strokeWidth={1.9} />
                Open clip
              </button>
              <button
                className="button button--secondary"
                onClick={() => void onRevealRecordingInFolder(selectedSession.location)}
                type="button"
              >
                <FolderOpen aria-hidden="true" size={16} strokeWidth={1.9} />
                Open folder
              </button>
              <button
                className="button button--emphasis"
                onClick={() => {
                  videoRef.current?.pause()
                  setIsReportOpen(true)
                }}
                type="button"
              >
                <Bug aria-hidden="true" size={16} strokeWidth={1.9} />
                Bug report
              </button>
            </div>
          </section>
        </div>
      ) : null}

      {selectedSession && isReportOpen ? (
        <BugReportDialog
          filename={filenameFromPath(selectedSession.location)}
          key={selectedSession.location}
          onClose={() => {
            setIsReportOpen(false)
          }}
          onRevealRecordingInFolder={onRevealRecordingInFolder}
          recordingPath={selectedSession.location}
        />
      ) : null}

      {pendingDelete ? (
        <div
          className="sessions-panel__confirm-backdrop"
          onClick={(event) => {
            if (event.target === event.currentTarget && !isDeleting) {
              setPendingDelete(null)
            }
          }}
          role="presentation"
        >
          <section
            aria-label="Confirm deletion"
            aria-modal="true"
            className="sessions-panel__confirm-dialog"
            role="dialog"
          >
            <strong>Move to Trash</strong>
            <p>{pendingDelete.message}</p>
            <div className="sessions-panel__confirm-actions">
              <button
                className="button button--secondary"
                disabled={isDeleting}
                onClick={() => {
                  setPendingDelete(null)
                }}
                type="button"
              >
                Cancel
              </button>
              <button
                className="button button--danger"
                disabled={isDeleting}
                onClick={() => {
                  void confirmTrash()
                }}
                type="button"
              >
                <Trash2 aria-hidden="true" size={16} strokeWidth={1.9} />
                {isDeleting ? 'Moving…' : 'Move to Trash'}
              </button>
            </div>
          </section>
        </div>
      ) : null}
    </section>
  )
}
