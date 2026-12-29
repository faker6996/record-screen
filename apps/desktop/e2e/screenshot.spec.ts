import { expect, test, type Page } from '@playwright/test'

interface DecodedExport {
  action: 'copy' | 'save' | 'cancel'
  saveMode?: 'quick' | 'dialog'
  width: number
  height: number
  pixels: number[]
}

/** Matches the deterministic mockFrame() in services/screenshot-client.ts. */
function expectedSourcePixel(x: number, y: number): [number, number, number, number] {
  const cellX = Math.floor(x / 40) * 40
  const cellY = Math.floor(y / 40) * 40
  const isLight = (cellX / 40 + cellY / 40) % 2 === 0
  return [
    Math.round(cellX / 8),
    Math.round(cellY / 4),
    isLight ? 220 : 90,
    255,
  ]
}

function pixelAt(
  exported: DecodedExport,
  x: number,
  y: number,
): [number, number, number, number] {
  const idx = (y * exported.width + x) * 4
  return [
    exported.pixels[idx],
    exported.pixels[idx + 1],
    exported.pixels[idx + 2],
    exported.pixels[idx + 3],
  ]
}

async function openScreenshotSurface(
  page: Page,
  displays?: Array<{ x: number; y: number; width: number; height: number }>,
) {
  await page.addInitScript((spanned) => {
    window.__RECORD_SCREEN_SURFACE__ = 'screenshot'
    window.__RECORD_SCREEN_DISPLAYS__ = spanned
  }, displays)
  await page.goto('/')
  await expect(page.getByTestId('screenshot-surface')).toBeVisible()
  await expect(page.locator('.screenshot__loading')).toHaveCount(0)
}

async function drag(
  page: Page,
  startX: number,
  startY: number,
  endX: number,
  endY: number,
) {
  await page.mouse.move(startX, startY)
  await page.mouse.down()
  await page.mouse.move(endX, endY, { steps: 6 })
  await page.mouse.up()
}

async function decodeExportedResult(page: Page): Promise<DecodedExport> {
  await page.waitForFunction(
    () => window.__RECORD_SCREEN_SCREENSHOT_RESULT__ !== undefined,
  )
  return page.evaluate(async () => {
    const result = window.__RECORD_SCREEN_SCREENSHOT_RESULT__
    if (!result) {
      throw new Error('Missing screenshot result.')
    }
    if (!result.png) {
      return {
        action: result.action,
        saveMode: result.saveMode,
        width: 0,
        height: 0,
        pixels: [],
      }
    }
    const bitmap = await createImageBitmap(result.png)
    const canvas = document.createElement('canvas')
    canvas.width = bitmap.width
    canvas.height = bitmap.height
    const ctx = canvas.getContext('2d')
    if (!ctx) {
      bitmap.close()
      throw new Error('Canvas 2D unavailable.')
    }
    ctx.drawImage(bitmap, 0, 0)
    const { data, width, height } = ctx.getImageData(0, 0, bitmap.width, bitmap.height)
    bitmap.close()
    return {
      action: result.action,
      saveMode: result.saveMode,
      width,
      height,
      pixels: Array.from(data),
    }
  })
}

test.describe('screenshot annotation editor', () => {
  test('exports exact selection size, byte-identical unannotated pixels, red rect, blur, and undo', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)

    // Select a 240×200 region starting at (100, 100).
    await drag(page, 100, 100, 340, 300)
    await expect(page.getByTestId('screenshot-toolbar')).toBeVisible()
    await expect(page.getByTestId('screenshot-dimensions')).toHaveText('240 × 200')

    // Default tool is Rectangle (red #ef4444). Draw a rect inside selection: (140,140) -> (220,220).
    await expect(page.getByTestId('screenshot-tool-rect')).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    await drag(page, 140, 140, 220, 220)

    // Switch to Blur (B) and blur across multiple 40px checkerboard cells: (230, 120) -> (320, 260).
    await page.keyboard.press('b')
    await expect(page.getByTestId('screenshot-tool-blur')).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    await drag(page, 230, 120, 320, 260)

    // Copy via Enter and verify pixels.
    await page.keyboard.press('Enter')
    const exported = await decodeExportedResult(page)
    expect(exported.action).toBe('copy')
    expect(exported.width).toBe(240)
    expect(exported.height).toBe(200)

    // Unannotated corner pixel (local 10, 10 -> image 110, 110) must be byte-identical to source.
    expect(pixelAt(exported, 10, 10)).toEqual(expectedSourcePixel(110, 110))

    // Rectangle top edge (local 80, 40 -> image 180, 140) must have red (#ef4444) pixels.
    const rectEdgePixel = pixelAt(exported, 80, 40)
    expect(rectEdgePixel[0]).toBeGreaterThan(220)
    expect(rectEdgePixel[1]).toBeLessThan(90)
    expect(rectEdgePixel[2]).toBeLessThan(90)
    expect(rectEdgePixel[3]).toBe(255)

    // Blurred region spans checkerboard boundaries; at least some pixels must differ from source and remain opaque.
    let changedBlurPixels = 0
    for (let ly = 30; ly < 150; ly += 10) {
      for (let lx = 140; lx < 210; lx += 10) {
        const actual = pixelAt(exported, lx, ly)
        const source = expectedSourcePixel(100 + lx, 100 + ly)
        expect(actual[3]).toBe(255)
        if (
          actual[0] !== source[0] ||
          actual[1] !== source[1] ||
          actual[2] !== source[2]
        ) {
          changedBlurPixels += 1
        }
      }
    }
    expect(changedBlurPixels).toBeGreaterThan(10)

    // Undo twice (removes blur, then removes red rectangle) and re-copy.
    await page.evaluate(() => {
      delete window.__RECORD_SCREEN_SCREENSHOT_RESULT__
    })
    await page.keyboard.press('Control+z')
    await page.keyboard.press('Control+z')
    await page.keyboard.press('Enter')

    const afterUndo = await decodeExportedResult(page)
    expect(afterUndo.width).toBe(240)
    expect(afterUndo.height).toBe(200)
    expect(pixelAt(afterUndo, 80, 40)).toEqual(expectedSourcePixel(180, 140))
  })

  test('dismissing the save dialog keeps selection and annotations', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)

    await drag(page, 120, 120, 320, 280)
    await expect(page.getByTestId('screenshot-toolbar')).toBeVisible()
    await drag(page, 150, 150, 250, 230)

    await page.evaluate(() => {
      window.__RECORD_SCREEN_SCREENSHOT_DISMISS_SAVE__ = true
      delete window.__RECORD_SCREEN_SCREENSHOT_RESULT__
    })

    // Trigger Save as dialog (Ctrl+Shift+S), which mock dismisses by returning null.
    await page.keyboard.press('Control+Shift+s')
    // The button is disabled for as long as the save is pending.
    await expect(page.getByTestId('screenshot-save-as')).toBeEnabled()

    // Confirm nothing was saved on dismiss.
    const dismissedResult = await page.evaluate(
      () => window.__RECORD_SCREEN_SCREENSHOT_RESULT__,
    )
    expect(dismissedResult).toBeUndefined()

    // Copy now and verify the rectangle annotation is still present.
    await page.keyboard.press('Control+c')
    const exported = await decodeExportedResult(page)
    expect(exported.action).toBe('copy')
    expect(exported.width).toBe(200)
    expect(exported.height).toBe(160)
    // Top edge of rectangle at local (80, 30) -> image (200, 150) is red.
    const rectPixel = pixelAt(exported, 80, 30)
    expect(rectPixel[0]).toBeGreaterThan(220)
    expect(rectPixel[1]).toBeLessThan(90)
  })

  test('typing letters in text tool does not switch tools and Escape cancels the text, then closes at once', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)

    await drag(page, 100, 100, 420, 340)
    await expect(page.getByTestId('screenshot-toolbar')).toBeVisible()

    // Draw a rectangle so we can select it later.
    await drag(page, 140, 140, 260, 220)

    // Switch to Text tool (T) and click inside selection.
    await page.keyboard.press('t')
    await expect(page.getByTestId('screenshot-tool-text')).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    await page.mouse.click(200, 260)

    const textarea = page.getByTestId('screenshot-text-input')
    await expect(textarea).toBeVisible()

    // Type shortcut letters; tool must remain Text.
    await textarea.type('rvboalpnh')
    await expect(textarea).toHaveValue('rvboalpnh')
    await expect(page.getByTestId('screenshot-tool-text')).toHaveAttribute(
      'aria-pressed',
      'true',
    )

    // Escape 1: cancels just the text input; selection and toolbar remain.
    await page.keyboard.press('Escape')
    await expect(textarea).toHaveCount(0)
    await expect(page.getByTestId('screenshot-toolbar')).toBeVisible()

    // Switch to Select (V) and click on the rectangle border to select it.
    await page.keyboard.press('v')
    await page.mouse.click(180, 140)

    // Escape 2: closes at once, even with a region and a selected shape.
    await page.keyboard.press('Escape')
    const canceled = await decodeExportedResult(page)
    expect(canceled.action).toBe('cancel')
  })

  test('scales coordinates accurately when viewport differs from 1280×720 image size', async ({
    page,
  }) => {
    // 640×360 viewport displaying a 1280×720 image => 2× scale in both axes.
    await page.setViewportSize({ width: 640, height: 360 })
    await openScreenshotSurface(page)

    // Drag 100×80 CSS px from (50, 40) to (150, 120) => 200×160 image px at (100, 80).
    await drag(page, 50, 40, 150, 120)
    await expect(page.getByTestId('screenshot-toolbar')).toBeVisible()
    await expect(page.getByTestId('screenshot-dimensions')).toHaveText('200 × 160')

    await page.keyboard.press('Enter')
    const exported = await decodeExportedResult(page)
    expect(exported.action).toBe('copy')
    expect(exported.width).toBe(200)
    expect(exported.height).toBe(160)

    // Verify unannotated pixels match exact image coordinates (100 + lx, 80 + ly).
    expect(pixelAt(exported, 15, 15)).toEqual(expectedSourcePixel(115, 95))
    expect(pixelAt(exported, 150, 110)).toEqual(expectedSourcePixel(250, 190))
  })

  test('undo and redo leave the current crop alone', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)
    await drag(page, 100, 100, 400, 300)
    await drag(page, 150, 150, 250, 250)

    // Shrink the crop with its south-east handle, then undo and redo the rectangle.
    await drag(page, 400, 300, 360, 280)
    await expect(page.getByTestId('screenshot-dimensions')).toHaveText('260 × 180')
    await page.keyboard.press('Control+z')
    await expect(page.getByTestId('screenshot-undo')).toBeDisabled()
    await expect(page.getByTestId('screenshot-dimensions')).toHaveText('260 × 180')
    await page.keyboard.press('Control+Shift+z')
    await expect(page.getByTestId('screenshot-redo')).toBeDisabled()
    await expect(page.getByTestId('screenshot-dimensions')).toHaveText('260 × 180')

    await page.keyboard.press('Enter')
    const exported = await decodeExportedResult(page)
    expect([exported.width, exported.height]).toEqual([260, 180])
    expect(pixelAt(exported, 100, 50).slice(0, 3)).toEqual([239, 68, 68])
  })

  test('never exports while a blur is still being dragged', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)
    await drag(page, 100, 100, 400, 300)
    await page.keyboard.press('b')
    await page.mouse.move(130, 130)
    await page.mouse.down()
    await page.mouse.move(350, 270, { steps: 4 })
    await page.keyboard.press('Enter')
    await page.keyboard.press('Control+s')
    await page.waitForTimeout(300)
    expect(
      await page.evaluate(() => window.__RECORD_SCREEN_SCREENSHOT_RESULT__),
    ).toBeUndefined()

    await page.mouse.up()
    await page.keyboard.press('Enter')
    const exported = await decodeExportedResult(page)
    // Every pixel of the blur, edges included, belongs to a block of one averaged color.
    for (const [x, y] of [[30, 30], [249, 30], [30, 169], [249, 169], [140, 100]]) {
      const color = pixelAt(exported, x, y)
      const inward = pixelAt(exported, x > 140 ? x - 8 : x + 8, y > 100 ? y - 8 : y + 8)
      expect(inward).toEqual(color)
    }
    // This block straddles four differently colored cells of the source.
    expect(pixelAt(exported, 60, 60)).not.toEqual(expectedSourcePixel(160, 160))
  })

  test('Enter on a toolbar button reached by keyboard activates that button', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)
    await drag(page, 100, 100, 400, 300)
    await page.getByTestId('screenshot-save').focus()
    await page.keyboard.press('Enter')
    const saved = await decodeExportedResult(page)
    expect([saved.action, saved.saveMode]).toEqual(['save', 'quick'])

    // A mouse click leaves the focus alone, so Enter still copies.
    await page.evaluate(() => {
      delete window.__RECORD_SCREEN_SCREENSHOT_RESULT__
      ;(document.activeElement as HTMLElement | null)?.blur()
    })
    await page.getByTestId('screenshot-tool-arrow').click()
    await page.keyboard.press('Enter')
    expect((await decodeExportedResult(page)).action).toBe('copy')
  })

  test('multi-line text stays visible while typing and is exported by Ctrl+S', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)
    await drag(page, 100, 100, 700, 400)
    await page.keyboard.press('t')
    await page.mouse.click(150, 150)
    const input = page.getByTestId('screenshot-text-input')
    await page.keyboard.type('Ghi chú tiếng Việt khá dài trên một dòng')
    await page.keyboard.press('Shift+Enter')
    await page.keyboard.type('dòng hai')
    const clipped = await input.evaluate(
      (el) => el.scrollHeight > el.clientHeight || el.scrollWidth > el.clientWidth,
    )
    expect(clipped).toBe(false)

    await page.keyboard.press('Control+s')
    const exported = await decodeExportedResult(page)
    expect(exported.action).toBe('save')
    const redIn = (top: number, bottom: number) => {
      let count = 0
      for (let y = top; y < bottom; y += 1) {
        for (let x = 50; x < 300; x += 1) {
          const [r, g, b] = pixelAt(exported, x, y)
          if (r === 239 && g === 68 && b === 68) count += 1
        }
      }
      return count
    }
    expect(redIn(50, 82)).toBeGreaterThan(100)
    expect(redIn(83, 115)).toBeGreaterThan(50)
  })

  test('small crops can be annotated', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)
    await drag(page, 205, 205, 229, 229)
    await page.keyboard.press('n')
    await page.mouse.click(217, 217)
    await expect(page.getByTestId('screenshot-undo')).toBeEnabled()
    await expect(page.getByTestId('screenshot-dimensions')).toHaveText('24 × 24')
  })

  test('a crop across two monitors exports in one piece and keeps the controls on one of them', async ({
    page,
  }) => {
    // Two halves of the 1280×720 viewport; the right monitor starts 100px lower.
    const left = { x: 0, y: 0, width: 640, height: 720 }
    const right = { x: 640, y: 100, width: 640, height: 620 }
    await openScreenshotSurface(page, [left, right])

    await drag(page, 440, 160, 1100, 400)
    await expect(page.getByTestId('screenshot-dimensions')).toHaveText('660 × 240')

    const toolbar = await page.getByTestId('screenshot-toolbar').boundingBox()
    expect(toolbar!.x).toBeGreaterThanOrEqual(right.x)
    expect(toolbar!.x + toolbar!.width).toBeLessThanOrEqual(right.x + right.width)
    expect(toolbar!.y).toBeGreaterThan(400)

    await page.keyboard.press('Enter')
    const exported = await decodeExportedResult(page)
    expect([exported.width, exported.height]).toEqual([660, 240])
    for (const [x, y] of [[10, 10], [199, 120], [200, 120], [650, 230]]) {
      expect(pixelAt(exported, x, y)).toEqual(expectedSourcePixel(440 + x, 160 + y))
    }
  })

  test('records the selected region with the chosen sound', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)
    await drag(page, 100, 100, 340, 300)

    const microphone = page.getByTestId('screenshot-record-microphone')
    const systemAudio = page.getByTestId('screenshot-record-system-audio')
    await expect(microphone).toHaveAttribute('aria-pressed', 'true')
    await microphone.click()
    await expect(microphone).toHaveAttribute('aria-pressed', 'false')
    await systemAudio.click()
    await expect(systemAudio).toHaveAttribute('aria-pressed', 'true')

    await page.getByTestId('screenshot-record').click()
    await expect
      .poll(() => page.evaluate(() => window.__RECORD_SCREEN_SCREENSHOT_RESULT__))
      .toEqual({
        action: 'record',
        region: { x: 100, y: 100, width: 240, height: 200 },
        choices: { micEnabled: false, systemAudioEnabled: true, supportsSystemAudio: true },
      })
  })

  test('the recording shortcut records the selection and asks for one first', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)
    const pressShortcut = () =>
      page.evaluate(() => window.dispatchEvent(new Event('screenshot://record-requested')))

    await pressShortcut()
    await expect(page.locator('.screenshot__notice')).toContainText('Drag over the part')

    await drag(page, 100, 100, 150, 300)
    await pressShortcut()
    await expect(page.getByTestId('screenshot-action-error')).toContainText('64 × 64')
    expect(await page.evaluate(() => window.__RECORD_SCREEN_SCREENSHOT_RESULT__)).toBeUndefined()

    await drag(page, 400, 100, 600, 300)
    await pressShortcut()
    await expect
      .poll(() => page.evaluate(() => window.__RECORD_SCREEN_SCREENSHOT_RESULT__?.region))
      .toEqual({ x: 400, y: 100, width: 200, height: 200 })
  })

  test('has no recording controls when a region cannot be recorded', async ({ page }) => {
    await page.addInitScript(() => {
      window.__RECORD_SCREEN_SCREENSHOT_RECORDING__ = null
    })
    await page.setViewportSize({ width: 1280, height: 720 })
    await openScreenshotSurface(page)
    await drag(page, 100, 100, 340, 300)
    await expect(page.getByTestId('screenshot-copy')).toBeVisible()
    await expect(page.getByTestId('screenshot-record')).toHaveCount(0)
  })
})
