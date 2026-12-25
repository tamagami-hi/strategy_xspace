import { type Page, expect, test } from '@playwright/test'
import { fromTheMenu, buildAndRun, closeTheSessionToday, csrfOf, signedInAsAdmin, patiently, openPart } from './support'

const LATE_PLAN = 'the late plan'
const PLAN_STARTS = '2026-10-22'
const LATE_LABEL = `${LATE_PLAN}, index_option, from ${PLAN_STARTS}`

async function enterTheLatePlan(page: Page) {
  const plans = (await (await patiently(() => page.request.get('/api/v1/brokerage-plans'))).json()) as { items: { name: string }[] }
  if (plans.items.some((row) => row.name === LATE_PLAN)) {
    return
  }
  const entered = await patiently(async () => page.request.post('/api/v1/admin/brokerage-plans', {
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
  }))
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
    plan: LATE_LABEL,
  })
  const cause = new RegExp(
    `^Brokerage unknown on \\d+ fills over \\d+ days, 2026-10-19 to 2026-10-2\\d: ${LATE_PLAN} has no row in force for index options before ${PLAN_STARTS}`,
  )
  const net = page.getByRole('group', { name: 'Net profit' })
  await expect(net.locator('strong')).toHaveText('unknown')
  await expect(net.getByText(cause)).toBeVisible()
  const rate = page.getByRole('group', { name: 'Win rate' })
  await expect(rate.locator('strong')).toHaveText('unknown')
  await expect(rate).toContainText('unknown wins')
  await expect(rate).not.toContainText('0 wins')
  await expect(
    page.getByRole('region', { name: 'Profit so far, day by day' }).getByText(/^The curve stops on 2026-10-\d\d, the first day with no net P&L: Brokerage/),
  ).toBeVisible()
  await openPart(page, 'Days')
  for (const chart of ['Calendar', 'Daily P&L']) {
    await expect(page.getByRole('region', { name: chart }).getByText(/with no net P&L (is|are) not drawn: Brokerage/)).toBeVisible()
  }
  const early = page.getByRole('table', { name: 'Days' }).getByRole('row', { name: /^2026-10-19/ })
  await expect(early).toContainText('unknownbrokerage, GST')
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('run setup names a plan that does not cover the range before the run starts', async ({ page }) => {
  await signedInAsAdmin(page)
  await enterTheLatePlan(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill('the covered straddle')
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: 'Run the covered straddle, version 1' })).toBeVisible()
  await page.getByLabel('From', { exact: true }).fill('2026-10-19')
  await page.getByLabel('To', { exact: true }).fill('2026-10-28')
  const plan = page.getByRole('combobox', { name: 'Brokerage plan' })
  await plan.selectOption({ label: LATE_LABEL })
  const note = page.getByRole('note').filter({ hasText: LATE_PLAN })
  await expect(note).toHaveText(
    `${LATE_PLAN} has no row in force for index options before ${PLAN_STARTS}, so brokerage, GST and every net figure read unknown from 2026-10-19 to 2026-10-21. Choose a plan in force from 2026-10-19, or none (excl. brokerage).`,
  )
  await expect(page.getByRole('button', { name: 'Start' })).toBeEnabled()
  await plan.selectOption({ label: 'none (excl. brokerage)' })
  await expect(note).toHaveCount(0)
})
