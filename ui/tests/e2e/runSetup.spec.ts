import { type Page, expect, test } from '@playwright/test'
import { signedInAsAdmin } from './support'

async function saveAndSetUp(page: Page, name: string) {
  await signedInAsAdmin(page)
  await page.getByRole('link', { name: 'New strategy' }).click()
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(name)
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${name}, version 1` })).toBeVisible()
  return page.getByRole('navigation', { name: 'Sections' })
}

for (const viewport of [
  { width: 1280, height: 720 },
  { width: 375, height: 667 },
]) {
  test(`run setup's index jumps and marks, and its calendar folds, at ${viewport.width} wide`, async ({ page }) => {
    await page.setViewportSize(viewport)
    const index = await saveAndSetUp(page, `the set-up straddle at ${viewport.width}`)
    await expect(index.getByRole('button', { name: 'The benchmark, nothing set' })).toBeVisible()
    await index.getByRole('button', { name: 'The base view, done' }).click()
    await expect(page.getByRole('group', { name: 'The base view' })).toBeInViewport()
    await expect(index.getByRole('button', { name: 'The base view, done' })).toHaveAttribute('aria-current', 'location')

    await index.getByRole('button', { name: 'The run, done' }).click()
    await page.getByLabel('Capital, ₹').fill('lots')
    await expect(index.getByRole('button', { name: 'The run, has a problem' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Start' })).toBeDisabled()
    await page.getByLabel('Capital, ₹').fill('')

    await index.getByRole('button', { name: 'The range, done' }).click()
    const range = page.getByRole('group', { name: 'The range' })
    await expect(range.getByText(/^INDICES\/NIFTY: \d+ days in the archive in this range$/)).toBeVisible()
    await expect(range.getByRole('table', { name: 'October 2026' })).toBeHidden()
    await range.getByRole('button', { name: 'Show the calendar' }).click()
    await expect(range.getByRole('table', { name: 'October 2026' })).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)

    await page.getByRole('button', { name: 'Start' }).click()
    await expect(page).toHaveURL(/\/jobs$/)
  })
}
