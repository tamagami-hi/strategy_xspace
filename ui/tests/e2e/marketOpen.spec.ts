import { type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, csrfOf, signedInAsAdmin, startTheRun } from './support'

const IST = 'Asia/Kolkata'
const WEEKEND = ['Sat', 'Sun']

function todayInIst() {
  return new Intl.DateTimeFormat('en-CA', { timeZone: IST }).format(new Date())
}

function weekdayInIst() {
  return new Intl.DateTimeFormat('en-GB', { timeZone: IST, weekday: 'short' }).format(new Date())
}

async function openTheSessionAllDay(page: Page) {
  const headers = { 'X-SSP-CSRF': await csrfOf(page) }
  const today = todayInIst()
  const listed = await (await page.request.get('/api/v1/admin/holidays')).json()
  const todays = (listed.items as { id: number; date: string }[]).filter((holiday) => holiday.date === today)
  for (const holiday of todays) {
    const removed = await page.request.delete(`/api/v1/admin/holidays/${holiday.id}`, { headers })
    expect(removed.ok()).toBe(true)
  }
  for (const exchange of ['NSE', 'BSE']) {
    const added = await page.request.post('/api/v1/admin/sessions', {
      headers,
      data: {
        exchange,
        segment: 'fo',
        open: '00:00:00',
        close: '23:59:59',
        expiring_index_close: null,
        effective_from: today,
        note: 'the end-to-end run',
      },
    })
    expect(added.status()).toBe(201)
  }
}

test('with the hold off, a backtest runs while the session is open and no page says it waits', async ({ page }) => {
  test.skip(WEEKEND.includes(weekdayInIst()), 'no F&O session is open on a weekend, whatever the calendar holds')
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await openTheSessionAllDay(page)
  try {
    const status = await (await page.request.get('/api/v1/market/status')).json()
    expect(status).toMatchObject({ session_open: true, hold_on: false, work_held: false, queued_work_starts_ts: null })
    await page.reload()
    await expect(page.getByText(/^The market is open until \d\d:\d\d\. Backtests run through the session$/)).toBeVisible()
    await expect(page.getByText(/Backtesting resumes at the close/)).toHaveCount(0)
    await page.getByRole('link', { name: 'New strategy' }).click()
    await page.getByRole('radio', { name: 'NIFTY' }).check()
    await page.getByLabel('Name', { exact: true }).fill('run in the session')
    await page.getByRole('button', { name: 'Save as version 1' }).click()
    await expect(page.getByRole('heading', { name: 'Run run in the session, version 1' })).toBeVisible()
    await expect(page.getByText(/the run starts after the close/)).toHaveCount(0)
    await startTheRun(page)
    const after = await (await page.request.get('/api/v1/market/status')).json()
    expect(after.session_open).toBe(true)
    await page.getByRole('link', { name: 'Replay' }).click()
    const picker = page.getByRole('group', { name: 'Strategy' })
    await expect(picker.getByRole('combobox').first()).toBeEnabled()
    await expect(picker).not.toContainText(/can be attached again/)
  } finally {
    await closeTheSessionToday(page)
  }
})
