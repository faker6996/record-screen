import { useEffect, useMemo, useState, type KeyboardEvent } from 'react'
import { Accelerator } from '../../../components/Accelerator'
import { desktopClient } from '../../../services/desktop-client'
import { errorMessage } from '../../../utils/error-message'
import type {
  PrintKeyStatus,
  ShortcutAction,
  ShortcutBinding,
  ShortcutIssue,
} from '../../../types/desktop'

interface ShortcutPanelProps {
  platform: string
  shortcuts: ShortcutBinding[]
  onFocusLauncher: () => Promise<void>
  onReset: () => Promise<void>
  onUpdateShortcut: (
    action: ShortcutAction,
    accelerator: string,
  ) => Promise<void>
}

function normalizeShortcutKey(key: string) {
  if (key.length === 1 && /^[a-z0-9]$/i.test(key)) {
    return key.toUpperCase()
  }

  switch (key) {
    case ' ':
      return 'Space'
    case 'ArrowUp':
      return 'Up'
    case 'ArrowDown':
      return 'Down'
    case 'ArrowLeft':
      return 'Left'
    case 'ArrowRight':
      return 'Right'
    case 'Escape':
      return 'Esc'
    case 'PrintScreen':
      return 'Print'
    default:
      return key.length > 1 ? key : null
  }
}

function captureAccelerator(event: KeyboardEvent<HTMLInputElement>) {
  const key = normalizeShortcutKey(event.key)
  if (!key || ['Meta', 'Control', 'Alt', 'Shift'].includes(event.key)) {
    return null
  }

  const modifiers: string[] = []
  if (event.metaKey || event.ctrlKey) {
    modifiers.push('CmdOrCtrl')
  }
  if (event.altKey) {
    modifiers.push('Alt')
  }
  if (event.shiftKey) {
    modifiers.push('Shift')
  }

  // Print is the one key that is safe to claim globally on its own.
  if (modifiers.length === 0 && key !== 'Print') {
    return null
  }

  return [...modifiers, key].join('+')
}

export function ShortcutPanel({
  platform,
  shortcuts,
  onFocusLauncher,
  onReset,
  onUpdateShortcut,
}: ShortcutPanelProps) {
  const primaryModifier = platform === 'macos' ? 'Cmd' : 'Ctrl'
  const [editingAction, setEditingAction] = useState<ShortcutAction | null>(null)
  const [draftAccelerator, setDraftAccelerator] = useState('')
  const [isSaving, setIsSaving] = useState(false)
  const [issues, setIssues] = useState<ShortcutIssue[]>([])
  const [printKey, setPrintKey] = useState<PrintKeyStatus | null>(null)
  const [printKeyError, setPrintKeyError] = useState<string | null>(null)
  const activeShortcut = useMemo(
    () => shortcuts.find((shortcut) => shortcut.action === editingAction) ?? null,
    [editingAction, shortcuts],
  )

  useEffect(() => {
    if (!activeShortcut) {
      return
    }

    setDraftAccelerator(activeShortcut.accelerator)
  }, [activeShortcut])

  useEffect(() => {
    let isDisposed = false
    desktopClient.getShortcutIssues().then(
      (nextIssues) => {
        if (!isDisposed) {
          setIssues(nextIssues)
        }
      },
      () => undefined,
    )
    desktopClient.getPrintKeyStatus().then(
      (status) => {
        if (!isDisposed) {
          setPrintKey(status)
        }
      },
      () => undefined,
    )
    return () => {
      isDisposed = true
    }
  }, [shortcuts])

  async function changePrintKey(change: () => Promise<PrintKeyStatus>) {
    setIsSaving(true)
    setPrintKeyError(null)
    try {
      setPrintKey(await change())
    } catch (changeError) {
      setPrintKeyError(errorMessage(changeError, 'Unable to change the Print key.'))
    } finally {
      setIsSaving(false)
    }
  }

  async function saveShortcut() {
    if (!editingAction || !draftAccelerator.trim()) {
      return
    }

    setIsSaving(true)
    try {
      await onUpdateShortcut(editingAction, draftAccelerator.trim())
      setEditingAction(null)
      setDraftAccelerator('')
    } finally {
      setIsSaving(false)
    }
  }

  return (
    <section className="shortcut-panel">
      <div className="row-list">
        {shortcuts.map((shortcut) => {
          const isEditing = editingAction === shortcut.action
          const print = shortcut.action === 'takeScreenshot' ? printKey : null
          const issue =
            print?.state === 'ready' || print?.state === 'available'
              ? null // The rows below say it better.
              : issues.find((entry) => entry.action === shortcut.action)

          return (
            <article
              className={`row shortcut-panel__item ${
                isEditing ? 'shortcut-panel__item--editing' : ''
              }`}
              key={shortcut.action}
            >
              <div className="row__copy row__copy--wide">
                <strong>{shortcut.label}</strong>
                <p className="row__note">{shortcut.description}</p>
                {issue ? (
                  <p className="shortcut-panel__issue" role="status">
                    <strong>{shortcut.accelerator.replace('CmdOrCtrl', primaryModifier)}</strong> is used by another program. Free it
                    there or choose different keys.
                    {print?.state === 'manual' ? (
                      <>
                        {' '}
                        You can also set your system shortcut to run <code>{print.command}</code>.
                      </>
                    ) : null}
                  </p>
                ) : null}
                {print?.state === 'available' ? (
                  <p className="shortcut-panel__issue" role="status">
                    Print opens your desktop’s screenshot tool.{' '}
                    <button
                      className="shortcut-panel__link"
                      disabled={isSaving}
                      onClick={() => void changePrintKey(desktopClient.takePrintKey)}
                      type="button"
                    >
                      Use Print for Record Screen
                    </button>
                  </p>
                ) : null}
                {print?.canGiveBack ? (
                  <p className="row__note">
                    Replaces your desktop’s screenshot tool.{' '}
                    <button
                      className="shortcut-panel__link"
                      disabled={isSaving}
                      onClick={() => void changePrintKey(desktopClient.giveBackPrintKey)}
                      type="button"
                    >
                      Give Print back
                    </button>
                  </p>
                ) : null}
                {print && printKeyError ? (
                  <p className="shortcut-panel__issue" role="alert">
                    {printKeyError}
                  </p>
                ) : null}
              </div>

              {!isEditing ? (
                <div className="row__control row__control--end">
                  <Accelerator accelerator={shortcut.accelerator} platform={platform} />
                  <button
                    aria-label={`Edit shortcut for ${shortcut.label}`}
                    className="button button--ghost button--small"
                    onClick={() => {
                      setEditingAction(shortcut.action)
                      setDraftAccelerator(shortcut.accelerator)
                    }}
                    type="button"
                  >
                    Edit
                  </button>
                </div>
              ) : (
                <div className="shortcut-panel__editor">
                  <label className="shortcut-panel__capture">
                    <span>Press the new shortcut</span>
                    <input
                      autoFocus
                      className="text-input shortcut-panel__capture-input"
                      onKeyDown={(event) => {
                        if (
                          event.key === 'Escape' &&
                          !event.metaKey &&
                          !event.ctrlKey &&
                          !event.altKey &&
                          !event.shiftKey
                        ) {
                          event.preventDefault()
                          setEditingAction(null)
                          setDraftAccelerator('')
                          return
                        }
                        if (
                          event.key === 'Enter' &&
                          !event.metaKey &&
                          !event.ctrlKey &&
                          !event.altKey &&
                          !event.shiftKey &&
                          draftAccelerator.trim()
                        ) {
                          event.preventDefault()
                          void saveShortcut()
                          return
                        }
                        event.preventDefault()
                        const accelerator = captureAccelerator(event)
                        if (accelerator) {
                          setDraftAccelerator(accelerator)
                        }
                      }}
                      onChange={() => undefined}
                      readOnly
                      type="text"
                      value={draftAccelerator.replace('CmdOrCtrl', primaryModifier)}
                    />
                  </label>
                  <div className="shortcut-panel__editor-actions">
                    <button
                      className="button button--emphasis"
                      disabled={!draftAccelerator.trim() || isSaving}
                      onClick={() => {
                        void saveShortcut()
                      }}
                      type="button"
                    >
                      Save
                    </button>
                    <button
                      className="button button--secondary"
                      onClick={() => {
                        setEditingAction(null)
                        setDraftAccelerator('')
                      }}
                      type="button"
                    >
                      Cancel
                    </button>
                  </div>
                  <p className="shortcut-panel__hint">
                    Include {primaryModifier}, Shift or Alt. Print also works on its own.
                  </p>
                </div>
              )}
            </article>
          )
        })}
      </div>

      <div className="shortcut-panel__actions">
        <button
          className="button button--ghost"
          onClick={() => void onFocusLauncher()}
          type="button"
        >
          Show launcher
        </button>
        <button
          className="button button--ghost"
          onClick={() => void onReset()}
          type="button"
        >
          Reset defaults
        </button>
      </div>
    </section>
  )
}
