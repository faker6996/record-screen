import { ArrowDown, ArrowUp, Check, Copy, FolderOpen, Plus, Trash2, X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { desktopClient } from '../../../services/desktop-client'
import type { BugReportDraft, BugReportForm } from '../../../types/bug-report'
import { errorMessage } from '../../../utils/error-message'

interface BugReportDialogProps {
  filename: string
  onClose: () => void
  onRevealRecordingInFolder: (recordingPath: string) => Promise<void>
  recordingPath: string
}

interface Step {
  id: number
  text: string
}

const COPIED_MS = 2_000

let nextStepId = 0

function toSteps(texts: string[]): Step[] {
  return (texts.length > 0 ? texts : ['']).map((text) => ({ id: nextStepId++, text }))
}

/** Saves and loads in the order they were asked for, so that a reopened form is never behind. */
let pendingSave: Promise<unknown> = Promise.resolve()

function saveDraft(recordingPath: string, draft: BugReportDraft) {
  pendingSave = pendingSave
    .then(() => desktopClient.saveBugReportDraft(recordingPath, draft))
    .catch((error: unknown) => {
      console.error('[bug-report] unable to keep the draft', error)
    })
}

export function BugReportDialog({
  filename,
  onClose,
  onRevealRecordingInFolder,
  recordingPath,
}: BugReportDialogProps) {
  const [form, setForm] = useState<BugReportForm | null>(null)
  const [steps, setSteps] = useState<Step[]>([])
  const [isCopied, setIsCopied] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const titleRef = useRef<HTMLInputElement | null>(null)
  const stepInputs = useRef(new Map<number, HTMLInputElement>())
  const stepToFocus = useRef<number | null>(null)

  useEffect(() => {
    let isDisposed = false
    pendingSave
      .then(() => desktopClient.getBugReport(recordingPath))
      .then((loaded) => {
        if (!isDisposed) {
          setForm(loaded)
          setSteps(toSteps(loaded.draft.steps))
        }
      })
      .catch((loadError: unknown) => {
        if (!isDisposed) {
          setError(errorMessage(loadError, 'Unable to open the bug report.'))
        }
      })
    return () => {
      isDisposed = true
    }
  }, [recordingPath])

  const isLoaded = form !== null
  useEffect(() => {
    if (isLoaded) {
      titleRef.current?.focus()
    }
  }, [isLoaded])

  useEffect(() => {
    if (stepToFocus.current !== null) {
      stepInputs.current.get(stepToFocus.current)?.focus()
      stepToFocus.current = null
    }
  }, [steps])

  useEffect(() => {
    if (!isCopied) {
      return
    }
    const timer = window.setTimeout(() => setIsCopied(false), COPIED_MS)
    return () => window.clearTimeout(timer)
  }, [isCopied])

  function update(changes: Partial<BugReportDraft>) {
    if (!form) {
      return
    }
    const draft = { ...form.draft, ...changes }
    setForm({ ...form, draft })
    setIsCopied(false)
    saveDraft(recordingPath, draft)
  }

  function updateSteps(next: Step[], focusId?: number) {
    stepToFocus.current = focusId ?? null
    setSteps(next)
    update({ steps: next.map((step) => step.text) })
  }

  function addStep(index: number) {
    const [step] = toSteps([''])
    updateSteps([...steps.slice(0, index), step, ...steps.slice(index)], step.id)
  }

  function moveStep(index: number, offset: -1 | 1) {
    const next = [...steps]
    const [step] = next.splice(index, 1)
    next.splice(index + offset, 0, step)
    updateSteps(next, step.id)
  }

  function removeStep(index: number) {
    const next = steps.filter((_, position) => position !== index)
    const remaining = next.length > 0 ? next : toSteps([''])
    updateSteps(remaining, remaining[Math.min(index, remaining.length - 1)].id)
  }

  async function copy() {
    if (!form) {
      return
    }
    try {
      await desktopClient.copyBugReport(recordingPath, form.draft)
      setError(null)
      setIsCopied(true)
    } catch (copyError) {
      setError(errorMessage(copyError, 'Unable to copy the report.'))
    }
  }

  function renderInput(label: string, field: 'app' | 'os' | 'display', placeholder: string) {
    return (
      <div className="row">
        <label className="row__copy" htmlFor={`bug-report-${field}`}>
          {label}
        </label>
        <div className="row__control">
          <input
            autoComplete="off"
            className="text-input bug-report__input"
            id={`bug-report-${field}`}
            onChange={(event) => update({ [field]: event.target.value })}
            placeholder={placeholder}
            type="text"
            value={form?.draft[field] ?? ''}
          />
        </div>
      </div>
    )
  }

  function renderTextArea(label: string, field: 'expected' | 'actual', placeholder: string) {
    return (
      <div className="bug-report__field">
        <label className="section-title" htmlFor={`bug-report-${field}`}>
          {label}
        </label>
        <textarea
          className="text-input bug-report__textarea"
          id={`bug-report-${field}`}
          onChange={(event) => update({ [field]: event.target.value })}
          placeholder={placeholder}
          rows={3}
          value={form?.draft[field] ?? ''}
        />
      </div>
    )
  }

  return (
    <div
      className="bug-report__backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          onClose()
        }
      }}
      role="presentation"
    >
      <section
        aria-label={`Bug report for ${filename}`}
        aria-modal="true"
        className="bug-report"
        role="dialog"
      >
        <header className="bug-report__header">
          <div className="bug-report__heading">
            <h2 className="bug-report__title">Bug report</h2>
            <p className="bug-report__filename">{filename}</p>
          </div>
          <button
            aria-label="Close bug report"
            className="icon-button"
            onClick={onClose}
            type="button"
          >
            <X aria-hidden="true" size={16} strokeWidth={1.9} />
          </button>
        </header>

        {form ? (
          <div className="bug-report__body">
            <div className="bug-report__field">
              <label className="section-title" htmlFor="bug-report-title">
                Title
              </label>
              <input
                autoComplete="off"
                className="text-input"
                id="bug-report-title"
                onChange={(event) => update({ title: event.target.value })}
                placeholder="What goes wrong, in one line"
                ref={titleRef}
                type="text"
                value={form.draft.title}
              />
            </div>

            <div aria-label="Steps to reproduce" className="bug-report__field" role="group">
              <span className="section-title">Steps to reproduce</span>
              <ol className="bug-report__steps">
                {steps.map((step, index) => (
                  <li className="bug-report__step" key={step.id}>
                    <span aria-hidden="true" className="bug-report__step-number">
                      {index + 1}.
                    </span>
                    <input
                      aria-label={`Step ${index + 1}`}
                      autoComplete="off"
                      className="text-input bug-report__input"
                      onChange={(event) => {
                        updateSteps(
                          steps.map((item) =>
                            item.id === step.id ? { ...item, text: event.target.value } : item,
                          ),
                        )
                      }}
                      onKeyDown={(event) => {
                        // Enter also confirms a word in an input method, which must not add a step.
                        if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
                          event.preventDefault()
                          addStep(index + 1)
                        }
                      }}
                      ref={(input) => {
                        if (input) {
                          stepInputs.current.set(step.id, input)
                        } else {
                          stepInputs.current.delete(step.id)
                        }
                      }}
                      type="text"
                      value={step.text}
                    />
                    <button
                      aria-label={`Move step ${index + 1} up`}
                      className="icon-button"
                      disabled={index === 0}
                      onClick={() => moveStep(index, -1)}
                      title="Move up"
                      type="button"
                    >
                      <ArrowUp aria-hidden="true" size={16} strokeWidth={1.8} />
                    </button>
                    <button
                      aria-label={`Move step ${index + 1} down`}
                      className="icon-button"
                      disabled={index === steps.length - 1}
                      onClick={() => moveStep(index, 1)}
                      title="Move down"
                      type="button"
                    >
                      <ArrowDown aria-hidden="true" size={16} strokeWidth={1.8} />
                    </button>
                    <button
                      aria-label={`Remove step ${index + 1}`}
                      className="icon-button"
                      disabled={steps.length === 1 && step.text === ''}
                      onClick={() => removeStep(index)}
                      title="Remove"
                      type="button"
                    >
                      <Trash2 aria-hidden="true" size={16} strokeWidth={1.8} />
                    </button>
                  </li>
                ))}
              </ol>
              <button
                className="button button--ghost button--small bug-report__add-step"
                onClick={() => addStep(steps.length)}
                type="button"
              >
                <Plus aria-hidden="true" size={15} strokeWidth={1.9} />
                Add step
              </button>
            </div>

            {renderTextArea('Expected', 'expected', 'What should happen')}
            {renderTextArea('Actual', 'actual', 'What happens instead')}

            <div className="bug-report__field">
              <span className="section-title">Environment</span>
              <div className="row-list">
                {renderInput('App', 'app', 'Name and version of the app with the bug')}
                {renderInput('OS', 'os', 'Not saved with this recording')}
                {renderInput('Display', 'display', 'Not saved with this recording')}
                {form.recorded && form.recorderVersion ? (
                  <div className="row">
                    <span className="row__copy">Recorded</span>
                    <p className="row__value">
                      {form.recorded}, with Record Screen {form.recorderVersion}
                    </p>
                  </div>
                ) : null}
              </div>
            </div>
          </div>
        ) : null}

        {error ? (
          <div className="notice notice--danger" role="alert">
            <p>{error}</p>
          </div>
        ) : null}

        <footer className="bug-report__actions">
          <button
            className="button button--secondary"
            onClick={() => void onRevealRecordingInFolder(recordingPath)}
            type="button"
          >
            <FolderOpen aria-hidden="true" size={16} strokeWidth={1.9} />
            Open video folder
          </button>
          <button
            className="button button--emphasis bug-report__copy"
            disabled={!form}
            onClick={() => void copy()}
            type="button"
          >
            {isCopied ? (
              <Check aria-hidden="true" size={16} strokeWidth={2.2} />
            ) : (
              <Copy aria-hidden="true" size={16} strokeWidth={1.9} />
            )}
            <span aria-live="polite">{isCopied ? 'Copied' : 'Copy as Markdown'}</span>
          </button>
        </footer>
      </section>
    </div>
  )
}
