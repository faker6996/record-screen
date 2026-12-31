import { useEffect, useRef, useState } from 'react'
import { Accelerator } from '../../../components/Accelerator'
import { Switch } from '../../../components/Switch'
import { desktopClient } from '../../../services/desktop-client'
import type { PrintKeyStatus, ShortcutBinding } from '../../../types/desktop'
import { errorMessage } from '../../../utils/error-message'

interface WelcomeDialogProps {
  launchOnLoginByDefault: boolean
  onClose: () => Promise<void>
  onUpdateLaunchOnLogin: (enabled: boolean) => Promise<void>
  platform: string
  printKey: PrintKeyStatus
  screenshotShortcut: ShortcutBinding | null
}

export function WelcomeDialog({
  launchOnLoginByDefault,
  onClose,
  onUpdateLaunchOnLogin,
  platform,
  printKey,
  screenshotShortcut,
}: WelcomeDialogProps) {
  const [usePrint, setUsePrint] = useState(true)
  const [launchOnLogin, setLaunchOnLogin] = useState(launchOnLoginByDefault)
  const [isSaving, setIsSaving] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const saveButtonRef = useRef<HTMLButtonElement | null>(null)

  useEffect(() => {
    saveButtonRef.current?.focus()
  }, [])

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === 'Escape' && !isSaving) {
        event.preventDefault()
        void onClose()
      }
    }
    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [isSaving, onClose])

  async function save() {
    setIsSaving(true)
    setError(null)
    try {
      if (printKey.state === 'available' && usePrint) {
        await desktopClient.takePrintKey()
      }
      await onUpdateLaunchOnLogin(launchOnLogin)
      await onClose()
    } catch (saveError) {
      setError(errorMessage(saveError, 'Unable to save these settings.'))
      setIsSaving(false)
    }
  }

  return (
    <div
      className="welcome-dialog__backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget && !isSaving) {
          void onClose()
        }
      }}
      role="presentation"
    >
      <section
        aria-label="Set up Record Screen"
        aria-modal="true"
        className="welcome-dialog"
        data-testid="welcome-dialog"
        role="dialog"
      >
        <h2 className="welcome-dialog__title">Set up Record Screen</h2>

        <div className="row-list">
          <div className="row">
            {printKey.state === 'available' ? (
              <>
                <label className="row__copy row__copy--wide" htmlFor="welcome-print-key">
                  <strong>Use Print for screenshots</strong>
                  <span className="row__note">
                    Replaces your desktop’s screenshot tool on this key. You can undo it in Shortcuts.
                    {printKey.asksPermission
                      ? ' Your desktop asks for permission next: choose Allow or Share.'
                      : null}
                  </span>
                </label>
                <div className="row__control row__control--end">
                  <Switch
                    checked={usePrint}
                    disabled={isSaving}
                    id="welcome-print-key"
                    label="Use Print for screenshots"
                    onChange={setUsePrint}
                  />
                </div>
              </>
            ) : printKey.state === 'manual' ? (
              <div className="row__copy row__copy--wide">
                <strong>Print opens another program</strong>
                <span className="row__note">
                  To use it for screenshots, open your system’s keyboard settings and set Print to
                  run <code>{printKey.command}</code>.
                </span>
              </div>
            ) : (
              <>
                <div className="row__copy row__copy--wide">
                  <strong>Take a screenshot</strong>
                  <span className="row__note">Drag a region, mark it up, then copy or save it.</span>
                </div>
                {screenshotShortcut ? (
                  <div className="row__control row__control--end">
                    <Accelerator
                      accelerator={screenshotShortcut.accelerator}
                      platform={platform}
                    />
                  </div>
                ) : null}
              </>
            )}
          </div>

          <div className="row">
            <label className="row__copy row__copy--wide" htmlFor="welcome-launch-on-login">
              <strong>Start when I log in</strong>
              <span className="row__note">
                Waits in the {platform === 'macos' ? 'menu bar' : 'system tray'}, so the shortcuts
                always work.
              </span>
            </label>
            <div className="row__control row__control--end">
              <Switch
                checked={launchOnLogin}
                disabled={isSaving}
                id="welcome-launch-on-login"
                label="Start when I log in"
                onChange={setLaunchOnLogin}
              />
            </div>
          </div>
        </div>

        {error ? (
          <p className="welcome-dialog__error" role="alert">
            {error}
          </p>
        ) : null}

        <div className="welcome-dialog__actions">
          <button
            className="button button--secondary"
            disabled={isSaving}
            onClick={() => void onClose()}
            type="button"
          >
            Not now
          </button>
          <button
            className="button button--emphasis"
            disabled={isSaving}
            onClick={() => void save()}
            ref={saveButtonRef}
            type="button"
          >
            Save
          </button>
        </div>
      </section>
    </div>
  )
}
