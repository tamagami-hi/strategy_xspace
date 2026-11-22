import { type Page, expect, test } from '@playwright/test'
import { declareParameter, signedInAsAdmin } from './support'

async function saveAndSweep(page: Page, name: string) {
  await signedInAsAdmin(page)
  await page.getByRole('link', { name: 'New strategy' }).click()
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(name)
  await declareParameter(page, 1, 'sl_pct', '25', '20 30')
  const leg = page.getByRole('group', { name: 'Leg 1' })
  await leg.getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await leg.getByRole('combobox', { name: 'Stop-loss value: set to' }).selectOption('sl_pct')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await page.getByRole('link', { name: 'Sweep this version instead' }).click()
  await expect(page.getByRole('heading', { name: `Sweep ${name}, version 1` })).toBeVisible()
  return page.getByRole('navigation', { name: 'Sections' })
}

for (const viewport of [
  { width: 1280, height: 720 },
  { width: 375, height: 667 },
]) {
  test(`sweep setup's index jumps and marks, and its calendar folds, at ${viewport.width} wide`, async ({ page }) => {
    await page.setViewportSize(viewport)
    const index = await saveAndSweep(page, `the indexed sweep at ${viewport.width}`)
    await expect(index.getByRole('button', { name: 'Walk-forward, nothing set' })).toBeVisible()
    await index.getByRole('button', { name: 'The parameters, done' }).click()
    await expect(page.getByRole('group', { name: 'The parameters' })).toBeInViewport()
    await expect(index.getByRole('button', { name: 'The parameters, done' })).toHaveAttribute('aria-current', 'location')

    await index.getByRole('button', { name: 'The search, has a problem' }).click()
    await expect(page.getByLabel('Trial count')).toHaveText('2 trials')
    await page.getByRole('combobox', { name: 'Objective' }).selectOption('net_pnl')
    await expect(index.getByRole('button', { name: 'The search, done' })).toBeVisible()

    await index.getByRole('button', { name: 'Walk-forward, nothing set' }).click()
    await page.getByRole('checkbox', { name: 'Walk-forward' }).check()
    await expect(index.getByRole('button', { name: 'Walk-forward, has a problem' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Start' })).toBeDisabled()
    await page.getByRole('checkbox', { name: 'Walk-forward' }).uncheck()
    await expect(index.getByRole('button', { name: 'Walk-forward, nothing set' })).toBeVisible()

    await index.getByRole('button', { name: 'The range, done' }).click()
    const range = page.getByRole('group', { name: 'The range' })
    await expect(range.getByText(/^INDICES\/NIFTY: \d+ days in the archive in this range$/)).toBeVisible()
    await expect(range.getByRole('table', { name: 'October 2026' })).toBeHidden()
    await range.getByRole('button', { name: 'Show the calendar' }).click()
    await expect(range.getByRole('table', { name: 'October 2026' })).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
    await expect(page.getByRole('button', { name: 'Start' })).toBeEnabled()
  })
}
