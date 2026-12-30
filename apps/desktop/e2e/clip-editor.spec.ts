import { expect, test, type Page } from '@playwright/test'

async function openPreview(page: Page) {
  await page.goto('/')
  await page.getByRole('button', { name: 'Recent' }).click()
  await page.getByRole('button', { name: /^product-walkthrough.mp4/ }).click()
  return page.getByRole('dialog', { name: 'Preview product-walkthrough.mp4' })
}

test.describe('trimming', () => {
  test('the keyboard moves the ends, and the copy says where it really starts', async ({
    page,
  }) => {
    const preview = await openPreview(page)
    const range = preview.getByTestId('clip-range')
    const save = preview.getByRole('button', { name: 'Save trimmed copy' })
    await expect(range).toHaveText('0:00.0 – 1:00.0')
    await expect(save).toBeDisabled()

    await preview.getByLabel('Start of the clip').focus()
    for (const key of ['PageUp', 'PageUp', 'PageUp', 'ArrowRight', 'ArrowRight', 'ArrowLeft']) {
      await page.keyboard.press(key)
    }
    await preview.getByLabel('End of the clip').focus()
    await page.keyboard.press('Shift+ArrowLeft')
    await expect(range).toHaveText('0:03.1 – 0:59.0')
    await expect(preview.getByText('The trimmed copy starts at 0:02.0')).toBeVisible()

    await save.click()
    await expect(
      preview.getByText('Saved product-walkthrough-trimmed.mp4, from 0:02.0 to 0:59.0.'),
    ).toBeVisible()
    await expect(preview.getByRole('button', { name: 'Show in folder' })).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('button', { name: /^product-walkthrough-trimmed.mp4/ })).toBeVisible()
    await expect(page.getByRole('button', { name: /^product-walkthrough.mp4/ })).toBeVisible()
  })

  test('the ends can be dragged but never cross', async ({ page }) => {
    const preview = await openPreview(page)
    const start = preview.getByLabel('Start of the clip')
    const box = await start.boundingBox()
    if (!box) {
      throw new Error('The trim bar is not visible.')
    }
    const y = box.y + box.height / 2
    await page.mouse.move(box.x + 7, y)
    await page.mouse.down()
    await page.mouse.move(box.x + box.width / 2, y, { steps: 5 })
    await page.mouse.up()
    await expect(preview.getByTestId('clip-range')).toHaveText(/^0:(29\.9|30\.\d) – 1:00\.0$/)

    await start.focus()
    await page.keyboard.press('End')
    await expect(preview.getByTestId('clip-range')).toHaveText('0:59.5 – 1:00.0')
  })

  test('a cancelled copy leaves the list as it was', async ({ page }) => {
    const preview = await openPreview(page)
    await preview.getByLabel('Start of the clip').focus()
    await page.keyboard.press('PageUp')
    await preview.getByRole('button', { name: 'Save trimmed copy' }).click()
    await preview.getByRole('button', { name: 'Cancel' }).click()
    await expect(preview.getByText('Saving a copy…')).toHaveCount(0)
    await page.waitForTimeout(800)
    await page.keyboard.press('Escape')
    await expect(page.getByText('2 recordings')).toBeVisible()
  })

  test('nothing is offered where videos cannot be edited', async ({ page }) => {
    await page.addInitScript(() => {
      window.__RECORD_SCREEN_MOCK_NO_CLIP_EDITOR__ = true
    })
    const preview = await openPreview(page)
    await expect(preview.getByRole('button', { name: 'Bug report' })).toBeVisible()
    await expect(preview.getByRole('button', { name: 'Save trimmed copy' })).toHaveCount(0)
  })
})

test.describe('exporting', () => {
  test('a GIF says that it has no sound, and shows its progress', async ({ page }) => {
    const preview = await openPreview(page)
    const format = preview.getByRole('group', { name: 'Export format' })
    await expect(format.getByRole('button', { name: 'MP4' })).toHaveAttribute('aria-pressed', 'true')
    await expect(preview.getByText('GIF files have no sound.')).toHaveCount(0)
    await format.getByRole('button', { name: 'GIF' }).click()
    await expect(preview.getByText('GIF files have no sound.')).toBeVisible()

    const start = preview.getByRole('button', { name: 'Export under 10 MB' })
    await start.click()
    await expect(preview.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '40')
    await expect(preview.getByText('Too large, trying a smaller version…')).toBeVisible()
    await expect(start).toBeDisabled()
    await expect(preview.getByText(/^Saved product-walkthrough-small.gif/)).toBeVisible()
    await expect(preview.getByRole('button', { name: 'Show in folder' })).toBeVisible()
  })

  test('the selected part is exported and shows up in the list', async ({ page }) => {
    const preview = await openPreview(page)
    await preview.getByLabel('Start of the clip').focus()
    await page.keyboard.press('PageUp')
    const range = (await preview.getByTestId('clip-range').textContent())?.replace(' – ', ' to ')
    await preview.getByRole('button', { name: 'Export under 10 MB' }).click()
    await expect(
      preview.getByText(`Saved product-walkthrough-small.mp4, from ${range}.`),
    ).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('button', { name: /^product-walkthrough-small.mp4/ })).toBeVisible()
  })

  test('cancelling an export leaves the list as it was', async ({ page }) => {
    const preview = await openPreview(page)
    await preview.getByRole('button', { name: 'Export under 10 MB' }).click()
    await preview.getByRole('button', { name: 'Cancel' }).click()
    await expect(preview.getByRole('progressbar')).toHaveCount(0)
    await page.waitForTimeout(800)
    await page.keyboard.press('Escape')
    await expect(page.getByText('2 recordings')).toBeVisible()
  })

  test('a video that cannot get small enough says what to do', async ({ page }) => {
    const message =
      'This does not fit into 10 MB with text that can still be read. Select about 24 seconds or less and try again.'
    await page.addInitScript((text) => {
      window.__RECORD_SCREEN_MOCK_EXPORT_ERROR__ = text
    }, message)
    const preview = await openPreview(page)
    await preview.getByRole('button', { name: 'Export under 10 MB' }).click()
    await expect(preview.getByRole('alert')).toHaveText(message)
    await expect(preview.getByRole('button', { name: 'Export under 10 MB' })).toBeEnabled()
  })
})
