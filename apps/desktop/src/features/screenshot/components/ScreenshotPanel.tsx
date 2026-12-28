import { Camera } from 'lucide-react'
import type { ReactNode } from 'react'
import { useState } from 'react'
import { Accelerator } from '../../../components/Accelerator'
import { StageHeader } from '../../../components/StageHeader'
import { screenshotClient } from '../../../services/screenshot-client'
import type { ShortcutBinding } from '../../../types/desktop'
import { errorMessage } from '../../../utils/error-message'

interface ScreenshotPanelProps {
  modeSwitch: ReactNode
  onEditShortcut: () => void
  onPickScreenshotDirectory: () => Promise<void>
  platform: string
  runtimeError: string | null
  screenshotDirectory: string
  shortcut: ShortcutBinding | null
}

export function ScreenshotPanel({
  modeSwitch,
  onEditShortcut,
  onPickScreenshotDirectory,
  platform,
  runtimeError,
  screenshotDirectory,
  shortcut,
}: ScreenshotPanelProps) {
  const [startError, setStartError] = useState<string | null>(null)
  const error = startError ?? runtimeError

  async function takeScreenshot() {
    setStartError(null)
    try {
      await screenshotClient.start()
    } catch (reason) {
      setStartError(errorMessage(reason, 'Unable to take a screenshot.'))
    }
  }

  return (
    <section aria-label="Screenshot controls" className="stage-page">
      <StageHeader
        aside={modeSwitch}
        description="Drag over any part of the screen, then draw on it, copy it, or save it."
        title="Take a screenshot"
      />

      {error ? (
        <section className="notice notice--danger" role="alert">
          <strong>Screenshot failed</strong>
          <p>{error}</p>
        </section>
      ) : null}

      <div className="row-list">
        <div className="row">
          <div className="row__copy">
            <strong>Shortcut</strong>
          </div>
          <div className="row__control">
            <span className="row__value">
              {shortcut ? (
                <Accelerator accelerator={shortcut.accelerator} platform={platform} />
              ) : (
                'Not set'
              )}
            </span>
            <button
              className="button button--ghost button--small"
              onClick={onEditShortcut}
              type="button"
            >
              Edit
            </button>
          </div>
        </div>
        <div className="row">
          <div className="row__copy">
            <strong>Save to</strong>
          </div>
          <div className="row__control">
            <span className="row__value" title={screenshotDirectory}>
              {screenshotDirectory}
            </span>
            <button
              aria-label="Change screenshot folder"
              className="button button--ghost button--small"
              onClick={() => void onPickScreenshotDirectory()}
              type="button"
            >
              Change
            </button>
          </div>
        </div>
      </div>

      <button
        className="button button--emphasis button--large"
        data-testid="launcher-screenshot-button"
        onClick={() => void takeScreenshot()}
        type="button"
      >
        <Camera aria-hidden="true" size={18} strokeWidth={1.9} />
        Take screenshot
      </button>
    </section>
  )
}
