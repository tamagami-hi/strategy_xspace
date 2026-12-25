import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, lotMasterAnswers, signedInAsAdmin, patiently, analysedInFull, openPart, TRADES_PARTS } from './support'

test.describe.configure({ mode: 'serial' })

const REFUSED = 503
const ANSWERED = 200
const ENDED_WITHIN_MS = 30_000
const PHONE = { width: 375, height: 812 }
const RUN_TABS = ['Summary', 'Trades', 'When it works', 'Risk and confidence', 'Costs and margin', 'All figures']
const ADMIN_PAGES = [
  'users',
  'usage',
  'jobs',
  'storage',
  'costs',
  'rates',
  'holidays',
  'events',
  'settings',
  'market',
  'audit',
]

async function queueALotRefresh(page: Page) {
  await page.getByRole('button', { name: 'Queue a lot refresh' }).click()
  const asked = page.getByRole('alertdialog', { name: 'Confirm the change' })
  await expect(asked).toContainText("Queue a lot refresh from the broker's public master.")
  await asked.getByRole('button', { name: 'Confirm' }).click()
}

async function analysesEnded(page: Page, path: string) {
  const ended = async () => {
    const run = (await (await patiently(() => page.request.get(`/api/v1${path}`))).json()) as { analyses: { status: string }[] }
    return run.analyses.every((each) => ['done', 'failed', 'cancelled'].includes(each.status))
  }
  await expect.poll(ended, { timeout: 60_000, message: "the run's full analysis and its margin end" }).toBe(true)
}

async function askToRemove(page: Page) {
  await page.getByRole('button', { name: 'Remove this run' }).click()
  return page.getByRole('alertdialog', { name: /^Remove the run “/ })
}

async function fitsThePhone(page: Page, where: string) {
  await page.waitForLoadState('networkidle')
  const width = await page.evaluate(() => document.documentElement.scrollWidth)
  expect(width, where).toBeLessThanOrEqual(PHONE.width)
}

test('a failed lot refresh shows in the shell, and a queued one that works clears it', async ({ page }) => {
  test.setTimeout(90_000)
  await signedInAsAdmin(page)
  await page.goto('/admin/market')
  await lotMasterAnswers(page, REFUSED)
  await queueALotRefresh(page)
  await expect(page.getByRole('status').filter({ hasText: /^The lot refresh is/ })).toBeVisible()
  const reminder = page.getByRole('alert').filter({ hasText: /^The lot refresh failed at/ })
  await expect(reminder).toContainText('503', { timeout: ENDED_WITHIN_MS })
  await expect(reminder).toContainText('No lot size changed.')

  await page.goto('/runs')
  await expect(reminder).toBeVisible()
  await reminder.getByRole('link', { name: 'Open the market page' }).click()
  await expect(page).toHaveURL(/\/admin\/market$/)
  await expect(page.getByRole('alert').filter({ hasText: /^The daily lot refresh failed at/ })).toBeVisible()

  await lotMasterAnswers(page, ANSWERED)
  await queueALotRefresh(page)
  await expect(
    page.getByText(/^Ran .* on the file of \d{4}-\d{2}-\d{2}: \d+ added, \d+ corrected, \d+ unchanged$/),
  ).toBeVisible({
    timeout: ENDED_WITHIN_MS,
  })
  await expect(page.getByRole('status').filter({ hasText: 'The lot refresh is done' })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a run is removed through its confirm step and is gone', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the removed straddle')
  const path = new URL(page.url()).pathname
  await analysedInFull(page)
  await analysesEnded(page, path)

  const asked = await askToRemove(page)
  await expect(asked.getByRole('heading', { name: /^Remove the run “the removed straddle.*”\?$/ })).toBeVisible()
  await expect(asked.getByText(/^Its results, adjustments and analyses go with it, and any comparison of it\./)).toBeVisible()
  await expect(asked.getByText('This cannot be undone.')).toBeVisible()
  await expect(asked.getByRole('button', { name: 'Cancel' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(asked).toHaveCount(0)
  await expect(page).toHaveURL(path)
  await expect(page.getByRole('table', { name: 'Every figure' })).toBeVisible()

  await (await askToRemove(page)).getByRole('button', { name: 'Remove the run' }).click()
  await expect(page).toHaveURL(/\/runs$/)
  await expect(page.getByRole('link', { name: /the removed straddle/ })).toHaveCount(0)

  await page.goto(path)
  await expect(page.getByRole('heading', { level: 1, name: 'This run is not here' })).toBeVisible()
  await expect(page.getByRole('group', { name: 'Net profit' })).toHaveCount(0)
  await page.getByRole('main').getByRole('link', { name: 'All runs' }).click()
  await expect(page).toHaveURL(/\/runs$/)
})

test('at 375 px the run page and the admin pages keep to the screen, the removal question whole', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the straddle held in one hand, with the long name a person gives it')
  await page.setViewportSize(PHONE)
  for (const tab of RUN_TABS) {
    await page.getByRole('tab', { name: tab }).click()
    await fitsThePhone(page, `the ${tab} tab`)
  }
  for (const part of TRADES_PARTS) {
    await openPart(page, part)
    await fitsThePhone(page, `the ${part} part of the Trades tab`)
  }
  const asked = await askToRemove(page)
  await expect(asked.getByText(/^Its results, adjustments and analyses go with it/)).toBeInViewport({ ratio: 1 })
  await expect(asked.getByRole('button', { name: 'Remove the run' })).toBeInViewport({ ratio: 1 })
  await asked.getByRole('button', { name: 'Cancel' }).click()
  for (const name of ADMIN_PAGES) {
    await page.goto(`/admin/${name}`)
    await fitsThePhone(page, `/admin/${name}`)
  }
})
