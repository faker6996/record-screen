import { expect, test, type Page } from '@playwright/test'

async function selectComboboxOption(
  page: Page,
  triggerTestId: string,
  optionLabel: string,
) {
  await page.getByTestId(triggerTestId).click()
  await page.getByRole('option', { name: optionLabel }).click()
}

test.describe('recorder launcher smoke', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/')
    await expect(page.getByRole('heading', { name: 'Ready to Record' })).toBeVisible()
  })

  test('starts preparing and can stop before active recording settles', async ({ page }) => {
    const recordButton = page.getByTestId('recorder-record-button')
    const statusPill = page.getByTestId('recorder-status-pill')
    const timer = page.locator('.recorder-panel__timer')

    await expect(statusPill).toHaveText('idle')
    await expect(recordButton).toContainText('Start recording')

    await recordButton.click()
    await expect(statusPill).toHaveText('starting')
    await expect(page.getByRole('heading', { name: 'Preparing Recorder' })).toBeVisible()
    await expect(timer).toContainText('Preparing…')
    await expect(recordButton).toContainText('Stop recording')

    await page.waitForTimeout(900)
    await recordButton.click()
    await expect(statusPill).toHaveText('finalizing')
    await expect(page.getByRole('heading', { name: 'Finalizing' })).toBeVisible()
    await expect(recordButton).toBeDisabled()

    await expect(page.getByRole('heading', { name: 'Ready to Record' })).toBeVisible({
      timeout: 5_000,
    })
    await expect(timer).toHaveCount(0)
    await expect(statusPill).toHaveText('idle', { timeout: 5_000 })
    await expect(recordButton).toContainText('Start recording')
  })

  test('records after preparing and moves through finalizing before idle', async ({ page }) => {
    const recordButton = page.getByTestId('recorder-record-button')
    const statusPill = page.getByTestId('recorder-status-pill')
    const timer = page.locator('.recorder-panel__timer')

    await recordButton.click()
    await expect(statusPill).toHaveText('starting')
    await expect(page.getByRole('heading', { name: 'Preparing Recorder' })).toBeVisible()
    await expect(timer).toContainText('Preparing…')
    await expect(statusPill).toHaveText('recording', { timeout: 8_000 })
    await expect(page.getByRole('heading', { name: 'Recording' })).toBeVisible()
    await expect(timer).toContainText('00:00:00')

    await recordButton.click()
    await expect(statusPill).toHaveText('finalizing')
    await expect(page.getByRole('heading', { name: 'Finalizing' })).toBeVisible()
    await expect(recordButton).toBeDisabled()

    await expect(statusPill).toHaveText('idle', { timeout: 5_000 })
    await expect(page.getByRole('heading', { name: 'Ready to Record' })).toBeVisible()
    await expect(recordButton).toContainText('Start recording')
  })

  test('simulates a full GUI recorder flow with mic controls and pause resume', async ({ page }) => {
    const recordButton = page.getByTestId('recorder-record-button')
    const statusPill = page.getByTestId('recorder-status-pill')
    const audioToggle = page.getByTestId('recorder-audio-toggle-button')
    const micCheckButton = page.getByTestId('recorder-mic-check-button')
    const pauseButton = page.getByTestId('recorder-pause-button')

    await expect(audioToggle).toHaveAttribute('aria-pressed', 'true')

    await audioToggle.click()
    await expect(audioToggle).toHaveAttribute('aria-pressed', 'false')
    await expect(page.getByText('Audio off')).toBeVisible()
    await expect(page.getByTestId('recorder-audio-input-trigger')).toBeDisabled()

    await audioToggle.click()
    await expect(audioToggle).toHaveAttribute('aria-pressed', 'true')
    await expect(page.getByTestId('recorder-audio-input-trigger')).toBeEnabled()

    await selectComboboxOption(page, 'recorder-capture-target-trigger', 'Display 2')
    await selectComboboxOption(page, 'recorder-audio-input-trigger', 'USB Audio Interface')

    await expect(page.getByTestId('recorder-capture-target-trigger')).toContainText('Display 2')
    await expect(page.getByTestId('recorder-audio-input-trigger')).toContainText('USB Audio Interface')

    await expect(micCheckButton).toContainText('Test input')
    await micCheckButton.click()
    await expect(micCheckButton).toContainText('Stop test')
    await expect(page.getByText('Mic detected')).toBeVisible()
    await micCheckButton.click()
    await expect(micCheckButton).toContainText('Test input')

    await recordButton.click()
    await expect(statusPill).toHaveText('starting')
    await expect(page.getByRole('heading', { name: 'Preparing Recorder' })).toBeVisible()
    await expect(statusPill).toHaveText('recording', { timeout: 8_000 })
    await expect(page.getByRole('heading', { name: 'Recording' })).toBeVisible()
    await expect(page.getByTestId('recorder-active-file')).toContainText('recording-preview.mp4')

    await pauseButton.click()
    await expect(statusPill).toHaveText('paused')
    await expect(page.getByRole('heading', { name: 'Paused' })).toBeVisible()
    await expect(pauseButton).toContainText('Resume')

    await pauseButton.click()
    await expect(statusPill).toHaveText('recording')
    await expect(page.getByRole('heading', { name: 'Recording' })).toBeVisible()
    await expect(pauseButton).toContainText('Pause')

    await recordButton.click()
    await expect(statusPill).toHaveText('finalizing')
    await expect(page.getByRole('heading', { name: 'Finalizing' })).toBeVisible()

    await expect(statusPill).toHaveText('idle', { timeout: 5_000 })
    await expect(page.getByRole('heading', { name: 'Ready to Record' })).toBeVisible()
    await expect(recordButton).toContainText('Start recording')
  })
})

test.describe('capture page', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/')
    await expect(page.getByRole('heading', { name: 'Ready to Record' })).toBeVisible()
  })

  test('source tiles switch the target and remember the previous choice', async ({ page }) => {
    const target = page.getByTestId('recorder-capture-target-trigger')
    const desktop = page.getByTestId('recorder-source-desktop')
    const windowTile = page.getByTestId('recorder-source-window')

    await expect(desktop).toHaveAttribute('aria-pressed', 'true')
    await selectComboboxOption(page, 'recorder-capture-target-trigger', 'Display 2')

    await windowTile.click()
    await expect(windowTile).toHaveAttribute('aria-pressed', 'true')
    await expect(target).toHaveText('Terminal')

    await desktop.click()
    await expect(desktop).toHaveAttribute('aria-pressed', 'true')
    await expect(target).toHaveText('Display 2')
  })

  test('muting audio ends a running microphone test', async ({ page }) => {
    const micCheckButton = page.getByTestId('recorder-mic-check-button')

    await micCheckButton.click()
    await expect(micCheckButton).toHaveText('Stop test')
    await page.getByTestId('recorder-audio-toggle-button').click()
    await expect(micCheckButton).toHaveText('Test input')
  })

  test('screenshot mode replaces the recorder controls', async ({ page }) => {
    const modes = page.getByRole('group', { name: 'Capture mode' })

    await modes.getByRole('button', { name: 'Screenshot' }).click()
    await expect(page.getByTestId('launcher-screenshot-button')).toBeVisible()
    await expect(page.getByTestId('recorder-record-button')).toHaveCount(0)

    await modes.getByRole('button', { name: 'Record' }).click()
    await expect(page.getByTestId('recorder-record-button')).toBeVisible()
  })
})

test.describe('blocked microphone', () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      window.__RECORD_SCREEN_MOCK_MICROPHONE_ERROR__ =
        'recording backend is unavailable: Windows is blocking the microphone for desktop apps.'
    })
    await page.goto('/')
    await page.getByTestId('recorder-record-button').click()
  })

  test('says why nothing was recorded and records without it on request', async ({ page }) => {
    const notice = page.getByRole('alert')
    await expect(notice).toContainText('The microphone is blocked')
    await expect(notice.getByRole('button', { name: 'Open microphone settings' })).toBeVisible()

    // Two presses within 0.8 seconds count as one, and nobody reads the notice faster than that.
    await page.waitForTimeout(900)
    await notice.getByRole('button', { name: 'Turn off microphone and record' }).click()
    await expect(page.getByTestId('recorder-status-pill')).toHaveText('recording')
    await expect(page.getByRole('alert')).toHaveCount(0)
    await expect(page.getByText('Audio off')).toBeVisible()
  })
})

test.describe('updates', () => {
  async function openWithLatestVersion(page: Page, version: string) {
    await page.addInitScript((latestVersion) => {
      window.__RECORD_SCREEN_MOCK_LATEST_VERSION__ = latestVersion
    }, version)
    await page.goto('/')
    await expect(page.getByRole('heading', { name: 'Ready to Record' })).toBeVisible()
  }

  test('offers a newer version until the check is turned off', async ({ page }) => {
    await openWithLatestVersion(page, '99.10.0')
    const update = page.getByRole('button', { name: 'Get version 99.10.0' })
    await expect(update).toBeVisible()

    await page.getByRole('button', { name: 'Settings' }).click()
    await page.getByRole('button', { name: 'Check for updates' }).click()
    await expect(update).toHaveCount(0)

    await page.reload()
    await expect(page.getByRole('heading', { name: 'Ready to Record' })).toBeVisible()
    await expect(update).toHaveCount(0)
  })

  test('says nothing about the same or an older version', async ({ page }) => {
    await openWithLatestVersion(page, '0.1.9')
    await expect(page.getByText(/^v\d/)).toBeVisible()
    await expect(page.getByRole('button', { name: /^Get version/ })).toHaveCount(0)
  })
})

test.describe('first run', () => {
  async function openAsNewUser(
    page: Page,
    state: 'available' | 'manual' | 'ready',
    asksPermission = false,
  ) {
    await page.addInitScript(([printKeyState, asks]) => {
      window.__RECORD_SCREEN_MOCK_PRINT_KEY__ = {
        state: printKeyState,
        canGiveBack: false,
        asksPermission: asks,
        command: 'record-screen-desktop --screenshot',
      }
    }, [state, asksPermission] as const)
    await page.goto('/')
    await expect(page.getByRole('dialog', { name: 'Set up Record Screen' })).toBeVisible()
  }

  test('saving takes over Print and starts at login, and Shortcuts can undo it', async ({
    page,
  }) => {
    await openAsNewUser(page, 'available')
    await page.getByRole('button', { name: 'Save' }).click()
    await expect(page.getByRole('dialog')).toHaveCount(0)

    await page.getByRole('button', { name: 'Settings' }).click()
    await expect(page.getByRole('button', { name: 'Launch on login' })).toHaveAttribute(
      'aria-pressed',
      'true',
    )

    await page.getByRole('button', { name: 'Shortcuts' }).click()
    await page.getByRole('button', { name: 'Give Print back' }).click()
    await page.getByRole('button', { name: 'Use Print for Record Screen' }).click()
    await expect(page.getByRole('button', { name: 'Give Print back' })).toBeVisible()
  })

  test('says which answer the desktop needs when it asks for permission', async ({ page }) => {
    await openAsNewUser(page, 'available', true)
    await expect(page.getByRole('dialog')).toContainText('choose Allow or Share')
  })

  test('an update offers Print again when the desktop still has it', async ({ page }) => {
    await page.addInitScript(() => {
      window.__RECORD_SCREEN_MOCK_UPDATED__ = true
    })
    await openAsNewUser(page, 'available')
    // The answer from before the update stays.
    await expect(page.getByRole('button', { name: 'Start when I log in' })).toHaveAttribute(
      'aria-pressed',
      'false',
    )
    await page.getByRole('button', { name: 'Save' }).click()
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await page.getByRole('button', { name: 'Shortcuts' }).click()
    await expect(page.getByRole('button', { name: 'Give Print back' })).toBeVisible()
  })

  test('an update asks nothing when Print already works', async ({ page }) => {
    await page.addInitScript(() => {
      window.__RECORD_SCREEN_MOCK_UPDATED__ = true
      window.__RECORD_SCREEN_MOCK_PRINT_KEY__ = {
        state: 'ready',
        canGiveBack: true,
        asksPermission: false,
        command: 'record-screen-desktop --screenshot',
      }
    })
    await page.goto('/')
    await page.getByRole('button', { name: 'Shortcuts' }).click()
    await expect(page.getByRole('button', { name: 'Give Print back' })).toBeVisible()
    await expect(page.getByRole('dialog')).toHaveCount(0)
  })

  test('switches turned off are respected and Escape changes nothing', async ({ page }) => {
    await openAsNewUser(page, 'available')
    await page.getByRole('button', { name: 'Use Print for screenshots' }).click()
    await page.getByRole('button', { name: 'Save' }).click()
    await page.getByRole('button', { name: 'Shortcuts' }).click()
    await expect(page.getByRole('button', { name: 'Use Print for Record Screen' })).toBeVisible()

    await page.reload()
    await expect(page.getByRole('dialog')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await page.getByRole('button', { name: 'Settings' }).click()
    await expect(page.getByRole('button', { name: 'Launch on login' })).toHaveAttribute(
      'aria-pressed',
      'false',
    )
  })

  test('explains what to do when the app cannot change the key', async ({ page }) => {
    await openAsNewUser(page, 'manual')
    await expect(page.getByRole('dialog')).toContainText('record-screen-desktop --screenshot')
  })
})
