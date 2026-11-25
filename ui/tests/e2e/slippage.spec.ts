import { expect, test } from '@playwright/test'
import { buildAndRun, closeTheSessionToday, signedInAsAdmin } from './support'

const UUID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/i
const PAISE_PER_RUPEE = 100

function paise(text: string | null) {
  const rupees = Number((text ?? '').replace(/[₹,]/g, ''))
  return Math.round(rupees * PAISE_PER_RUPEE)
}

test('a run shows the slippage its fills met, in Performance, Costs, beside what its percentage takes', async ({
  page,
}) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, 'the slipped straddle')
  await page.getByRole('tab', { name: 'Performance' }).click()
  const costs = page.getByRole('region', { name: 'Costs' })
  const section = costs.getByRole('region', { name: 'Slippage', exact: true })
  const measured = section.getByRole('group', { name: 'Measured slippage' })
  await expect(measured).toContainText('₹')
  await expect(measured).toContainText(/\d+ fills/)
  const tile = costs.locator('div[aria-label="Costs"]').getByRole('group', { name: 'Measured slippage' })
  const total = await tile.locator('strong').textContent()
  await expect(measured.locator('strong')).toHaveText(total ?? '')
  const part = (name: string) => section.getByRole('group', { name, exact: true }).locator('strong').textContent()
  const [spread, delay] = [await part('The spread'), await part('The delay')]
  expect(paise(spread) + paise(delay)).toBe(paise(total))
  await expect(section.getByRole('group', { name: 'What the percentage takes' })).toContainText(/₹.*fills in its scope/)
  await expect(section.getByText(/^This run fills each order at the touch 1 s after its decision/)).toBeVisible()
  for (const chart of ['Slippage by time of day', 'Distribution of slippage']) {
    await expect(section.getByRole('region', { name: chart }).getByRole('img', { name: chart })).toBeVisible()
  }
  const legs = section.getByRole('table', { name: 'Slippage by leg and side' })
  await expect(legs.getByRole('row').nth(1)).toContainText(/sold|bought/)
  await expect(legs.getByRole('columnheader', { name: 'Delay' })).toBeVisible()
  const worst = section.getByRole('table', { name: 'The worst fills' })
  await expect(worst.getByRole('row').nth(1)).toContainText(/NIFTY [\d,]+(\.\d+)? (CE|PE)/)
  await expect(section).not.toContainText(UUID)
  await expect(page.getByRole('alert')).toHaveCount(0)
})
