import { expect, test, type Page } from '@playwright/test'

async function openReport(page: Page, filename: string) {
  await page.getByRole('button', { name: new RegExp(`^${filename}`) }).click()
  await page
    .getByRole('dialog', { name: `Preview ${filename}` })
    .getByRole('button', { name: 'Bug report' })
    .click()
  const report = page.getByRole('dialog', { name: `Bug report for ${filename}` })
  await expect(report.getByLabel('Title')).toBeFocused()
  return report
}

test.describe('bug report', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/')
    await page.getByRole('button', { name: 'Recent' }).click()
  })

  test('steps can be added, reordered and removed, and the report is copied', async ({ page }) => {
    const report = await openReport(page, 'product-walkthrough.mp4')
    await report.getByLabel('Title').fill('Nút <Lưu> không phản hồi')
    await report.getByLabel('Step 1', { exact: true }).fill('Second')
    await page.keyboard.press('Enter')
    await expect(report.getByLabel('Step 2', { exact: true })).toBeFocused()
    await page.keyboard.type('First')
    await report.getByRole('button', { name: 'Add step' }).click()
    await page.keyboard.type('Wrong')
    await report.getByRole('button', { name: 'Move step 2 up' }).click()
    await expect(report.getByLabel('Step 1', { exact: true })).toBeFocused()
    await report.getByRole('button', { name: 'Remove step 3' }).click()
    await report.getByLabel('Expected').fill('It saves.\nIt closes.')
    await report.getByLabel('Actual').fill('Nothing.')
    await report.getByLabel('App', { exact: true }).fill('Notes 2.4')

    await report.getByRole('button', { name: 'Copy as Markdown' }).click()
    await expect(report.getByRole('button', { name: 'Copied' })).toBeVisible()
    expect(await page.evaluate(() => window.__RECORD_SCREEN_COPIED_BUG_REPORT__)).toEqual({
      title: 'Nút <Lưu> không phản hồi',
      steps: ['First', 'Second'],
      expected: 'It saves.\nIt closes.',
      actual: 'Nothing.',
      app: 'Notes 2.4',
      os: 'Ubuntu 26.04 LTS (X11)',
      display: '1920 × 1080 at 100%',
    })
  })

  test('a closed report keeps its contents, and each recording has its own', async ({ page }) => {
    let report = await openReport(page, 'product-walkthrough.mp4')
    await report.getByLabel('Title').fill('Crash on start')
    await report.getByLabel('Step 1', { exact: true }).fill('Open the app')

    // Escape closes the report first and the preview second.
    await page.keyboard.press('Escape')
    await expect(report).toHaveCount(0)
    await expect(page.getByRole('dialog')).toHaveCount(1)
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await page.getByRole('button', { name: 'Settings' }).click()
    await page.getByRole('button', { name: 'Recent' }).click()

    report = await openReport(page, 'bug-repro.mov')
    await expect(report.getByLabel('Title')).toHaveValue('')
    await report.getByRole('button', { name: 'Close bug report' }).click()
    await page.getByRole('button', { name: 'Close preview' }).click()

    report = await openReport(page, 'product-walkthrough.mp4')
    await expect(report.getByLabel('Title')).toHaveValue('Crash on start')
    await expect(report.getByLabel('Step 1', { exact: true })).toHaveValue('Open the app')
  })

  test('an older recording leaves the environment empty', async ({ page }) => {
    const report = await openReport(page, 'bug-repro.mov')
    await expect(report.getByLabel('OS', { exact: true })).toHaveValue('')
    await expect(report.getByLabel('Display', { exact: true })).toHaveValue('')
    await expect(report.getByText('with Record Screen')).toHaveCount(0)
  })
})
