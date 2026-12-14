import { expect, test } from '@playwright/test'
import { fromTheMenu, lotMasterAnswers, signedInAsAdmin } from './support'

const ANSWERED = 200
const STORED_DAY = '2026-10-28'
const NSE_READ_WITHIN_MS = 90_000
const DOWNLOADED_WITHIN_MS = 30_000

function istToday() {
  return new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Kolkata' }).format(new Date())
}

test("Lots by day shows NSE's stored day, the coverage, and downloads Dhan's file at once", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await fromTheMenu(page, 'Lots by day')
  await expect(page).toHaveURL(/\/admin\/lot-days$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Lots by day' })).toBeVisible()
  const coverage = page.getByRole('table', { name: 'Coverage by source' })
  const stored = coverage.getByRole('row').filter({ hasText: STORED_DAY })
  await expect(async () => {
    await page.reload()
    await expect(stored).toContainText('4 lots', { timeout: 2_000 })
  }).toPass({ timeout: NSE_READ_WITHIN_MS })
  await coverage.getByRole('button', { name: STORED_DAY }).click()
  await expect(page.getByLabel('Day', { exact: true })).toHaveValue(STORED_DAY)
  const lots = page.getByRole('table', { name: `Lots on ${STORED_DAY}` })
  await expect(lots.getByRole('row')).toHaveText([
    /^Underlying/,
    'NIFTYIndex future2026-11-2465NSE65',
    'NIFTYIndex option2026-11-0365NSE65',
  ])
  await lotMasterAnswers(page, ANSWERED)
  await page.getByRole('button', { name: "Download Dhan's file now" }).click()
  const asked = page.getByRole('alertdialog', { name: 'Confirm the change' })
  await expect(asked).toContainText("Download Dhan's instrument master now")
  await asked.getByRole('button', { name: 'Confirm' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'The lot refresh is done' })).toBeVisible({
    timeout: DOWNLOADED_WITHIN_MS,
  })
  const downloads = page.getByRole('table', { name: 'Dhan downloads' })
  const today = istToday()
  const newest = downloads.getByRole('row').nth(1)
  await expect(newest).toContainText(today)
  await expect(newest).toContainText('5 lots recorded', { timeout: DOWNLOADED_WITHIN_MS })
  await expect(coverage.getByRole('row').filter({ hasText: today })).toContainText('5 lots')
  await page.getByRole('button', { name: 'Latest day' }).click()
  const fromDhan = page.getByRole('table', { name: `Lots on ${today}` })
  await expect(fromDhan.getByRole('row').filter({ hasText: '2027-01-26' })).toHaveCount(4)
  await expect(fromDhan).toContainText('Dhan')
})
