import { type Page, expect, test } from '@playwright/test'
import { RUN_JOBS, fromTheMenu, roomForJobs, signedInAsAdmin } from './support'

async function saveAndSetUp(page: Page, name: string) {
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'New strategy')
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
    await expect(index.getByRole('button').first()).toHaveAccessibleName('The data, done')
    await expect(index.getByRole('button', { name: 'The benchmark, nothing set' })).toBeVisible()
    await index.getByRole('button', { name: 'The base view, done' }).click()
    await expect(page.getByRole('group', { name: 'The base view' })).toBeInViewport()
    await expect(index.getByRole('button', { name: 'The base view, done' })).toHaveAttribute('aria-current', 'location')

    await index.getByRole('button', { name: 'The run, done' }).click()
    await page.getByLabel('Capital, ₹').fill('lots')
    await expect(index.getByRole('button', { name: 'The run, has a problem' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Start' })).toBeDisabled()
    await page.getByLabel('Capital, ₹').fill('')

    await index.getByRole('button', { name: 'Per second, done' }).click()
    const range = page.getByRole('group', { name: 'Per second' })
    await expect(range.getByText(/^INDICES\/NIFTY: \d+ days in the archive in this range$/)).toBeVisible()
    await expect(range.getByRole('table', { name: 'October 2026' })).toBeHidden()
    await range.getByRole('button', { name: 'Show the calendar' }).click()
    await expect(range.getByRole('table', { name: 'October 2026' })).toBeVisible()
    const expiry = range.getByRole('cell', { name: '2026-10-20, in the archive, expiry day', exact: true })
    await expect(expiry.getByTitle('Expiry day')).toBeVisible()
    await expect(range.getByText(/the underlying's nearest options expire that day/)).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)

    await roomForJobs(page, RUN_JOBS)
    await page.getByRole('button', { name: 'Start' }).click()
    await expect(page).toHaveURL(/\/jobs$/)
  })
}

test('run setup sends the fill delay beside the fill model, 0 being the same touch', async ({ page }) => {
  await saveAndSetUp(page, 'the delayed straddle')
  const delay = page.getByLabel('Fill delay, seconds')
  await expect(delay).toHaveValue('1')
  await delay.fill('0')
  await expect(page.getByRole('radio', { name: "the same second's bid or ask, optimistic" })).toBeChecked()
  await delay.fill('-1')
  await expect(page.getByText('The fill delay is a whole number of seconds, 0 or more')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Start' })).toBeDisabled()
  await delay.fill('2')
  await expect(page.getByRole('radio', { name: "next second's bid or ask" })).toBeChecked()
  await roomForJobs(page, RUN_JOBS)
  const posted = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/api/v1/runs'))
  await page.getByRole('button', { name: 'Start' }).click()
  const body = (await posted).postDataJSON()
  expect([body.fill_model, body.fill_delay_seconds]).toEqual(['next_touch', 2])
  await expect(page).toHaveURL(/\/jobs$/)
})
