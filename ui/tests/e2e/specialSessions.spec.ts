import { type Page, expect, test } from '@playwright/test'
import { csrfOf, fromTheMenu, savedStraddle, signedInAsAdmin, startTheRun, patiently, roomForJobs, ONE_JOB } from './support'

const DAY = '2026-10-26'
const RANGE = { from: DAY, to: '2026-10-28' }
const SPECIAL = '/api/v1/admin/special-sessions'

async function runsMade(page: Page) {
  const listed = (await (await patiently(() => page.request.get('/api/v1/runs?limit=500'))).json()) as { items: unknown[] }
  return listed.items.length
}

async function enterTheSpecialSession(page: Page) {
  await fromTheMenu(page, 'Special sessions')
  await expect(page.getByRole('heading', { level: 1, name: 'Special sessions' })).toBeVisible()
  const form = page.getByRole('form', { name: 'Enter a special session' })
  await form.getByLabel('Date').fill(DAY)
  await form.getByLabel('Opens').fill('11:40:00')
  await form.getByLabel('Closes').fill('14:00:02')
  await form.getByLabel('Label').fill('the end-to-end Muhurat')
  await form.getByLabel('Source').fill('e2e')
  await form.getByRole('button', { name: 'Enter the special session' }).click()
  const asked = page.getByRole('alertdialog', { name: 'Confirm the change' })
  await expect(asked).toContainText(`Enter the NSE fo special session on ${DAY}, 11:40:00 to 14:00:02`)
  await asked.getByRole('button', { name: 'Confirm' }).click()
  await expect(page.getByRole('cell', { name: '11:40:00 to 14:00:02' })).toBeVisible()
}

async function theDayReads(page: Page, view: RegExp) {
  await page.getByRole('tab', { name: 'Days' }).click()
  const row = page.getByRole('row').filter({ has: page.getByRole('cell', { name: DAY, exact: true }) })
  await expect(row.first()).toContainText(view)
  await page.getByRole('tab', { name: 'Overview' }).click()
}

test.afterEach(async ({ page }) => {
  const headers = { 'x-ssp-csrf': await csrfOf(page) }
  const listed = (await (await patiently(() => page.request.get(SPECIAL))).json()) as { items: { id: number }[] }
  for (const { id } of listed.items) {
    expect((await patiently(() => page.request.delete(`${SPECIAL}/${id}`, { headers }))).status()).toBe(204)
  }
})

test('a special session entered by the admin is traded or left out as each run asks, and a view leaves it out with no new run', async ({
  page,
}) => {
  test.setTimeout(240_000)
  await signedInAsAdmin(page)
  await enterTheSpecialSession(page)

  await savedStraddle(page, 'the Muhurat straddle, included')
  await startTheRun(page, { ...RANGE, special: 'include' })
  const included = page.url()
  await theDayReads(page, /kept/)

  await savedStraddle(page, 'the Muhurat straddle, left out')
  await startTheRun(page, { ...RANGE, special: 'leave_out' })
  await theDayReads(page, /filtered out: special_sessions/)

  await page.goto(included)
  const runs = await runsMade(page)
  await page.getByRole('button', { name: 'Adjust' }).click()
  const adjust = page.getByRole('dialog', { name: 'Adjust the result' })
  await adjust.getByRole('combobox', { name: 'Special sessions' }).selectOption('leave_out')
  await roomForJobs(page, ONE_JOB)
  await adjust.getByRole('button', { name: 'Apply' }).click()
  await expect(adjust).toHaveCount(0)
  await expect(page.getByText(/An adjustment: .*special sessions left out/)).toBeVisible()
  await theDayReads(page, /filtered out: special_sessions/)
  expect(await runsMade(page)).toBe(runs)
})
