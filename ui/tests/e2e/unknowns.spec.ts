import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, closeTheSessionToday, csrfOf, signedInAsAdmin } from './support'

const LATE_PLAN = 'the late plan'
const PLAN_STARTS = '2026-10-22'

async function enterTheLatePlan(page: Page) {
  const entered = await page.request.post('/api/v1/admin/brokerage-plans', {
    headers: { 'X-SSP-CSRF': await csrfOf(page) },
    data: {
      name: LATE_PLAN,
      instrument_kind: 'index_option',
      per_order_paise: 2000,
      pct: null,
      cap_paise: null,
      effective_from: PLAN_STARTS,
      note: null,
    },
  })
  expect(entered.status()).toBe(201)
}

test('a run whose plan starts mid-range names why its net figures are unknown', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await enterTheLatePlan(page)
  await buildAndRun(page, 'the late straddle', {
    from: '2026-10-19',
    to: '2026-10-28',
    plan: `${LATE_PLAN}, index_option, from ${PLAN_STARTS}`,
  })
  const cause = new RegExp(
    `^Brokerage unknown on \\d+ fills over \\d+ days, 2026-10-19 to 2026-10-2\\d: ${LATE_PLAN} has no row in force for index options before ${PLAN_STARTS}`,
  )
  const net = page.getByRole('group', { name: 'Net P&L' })
  await expect(net.locator('strong')).toHaveText('unknown')
  await expect(net.getByText(cause)).toBeVisible()
  const rate = page.getByRole('group', { name: 'Win rate' })
  await expect(rate).toContainText('unknown wins')
  await expect(rate).not.toContainText('0 wins')
  await expect(page.getByRole('region', { name: 'Daily P&L' }).getByText(/with no net P&L (is|are) not drawn: Brokerage/)).toBeVisible()
  await page.getByRole('tab', { name: 'Days' }).click()
  const early = page.getByRole('table', { name: 'Days' }).getByRole('row', { name: /^2026-10-19/ })
  await expect(early).toContainText('unknownbrokerage, GST')
  await expect(page.getByRole('alert')).toHaveCount(0)
})
