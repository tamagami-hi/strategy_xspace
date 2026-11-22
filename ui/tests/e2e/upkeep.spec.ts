import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, lotMasterAnswers, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const REFUSED = 503
const ANSWERED = 200
const ENDED_WITHIN_MS = 30_000
const PHONE = { width: 375, height: 812 }
const RUN_TABS = ['Overview', 'Performance', 'Risk', 'Trades', 'Days', 'Breakdowns', 'Statistics', 'Events']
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

async function askToDelete(page: Page) {
  await page.getByRole('button', { name: 'More actions' }).click()
  await page.getByRole('menuitem', { name: 'Delete this run' }).click()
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

test('a run is deleted through its confirm step and is gone', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the deleted straddle')
  const path = new URL(page.url()).pathname
  await page.getByRole('tab', { name: 'Statistics' }).click()
  await expect(page.getByRole('table', { name: 'Is the edge real in numbers' })).toBeVisible({ timeout: 60_000 })

  await askToDelete(page)
  await expect(
    page.getByText(/^Delete the deleted straddle.* for good\? Its results, adjustments and analyses go with it\./),
  ).toBeVisible()
  await page.getByRole('button', { name: 'Keep it' }).click()
  await expect(page).toHaveURL(path)
  await expect(page.getByRole('table', { name: 'Is the edge real in numbers' })).toBeVisible()

  await askToDelete(page)
  await page.getByRole('button', { name: 'Yes, delete' }).click()
  await expect(page).toHaveURL(/\/runs$/)
  await expect(page.getByRole('link', { name: /the deleted straddle/ })).toHaveCount(0)

  await page.goto(path)
  await expect(page.getByRole('alert')).toBeVisible()
  await expect(page.getByRole('group', { name: 'Net P&L' })).toHaveCount(0)
})

test('at 375 px the run page and the admin pages keep to the screen, the delete question whole', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the straddle held in one hand, with the long name a person gives it')
  await page.setViewportSize(PHONE)
  for (const tab of RUN_TABS) {
    await page.getByRole('tab', { name: tab }).click()
    await fitsThePhone(page, `the ${tab} tab`)
  }
  await askToDelete(page)
  await expect(page.getByText(/ for good\? Its results, adjustments and analyses go with it\./)).toBeInViewport({
    ratio: 1,
  })
  await expect(page.getByRole('button', { name: 'Yes, delete' })).toBeInViewport({ ratio: 1 })
  await page.getByRole('button', { name: 'Keep it' }).click()
  for (const name of ADMIN_PAGES) {
    await page.goto(`/admin/${name}`)
    await fitsThePhone(page, `/admin/${name}`)
  }
})
