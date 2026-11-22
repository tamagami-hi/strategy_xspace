import { type Page, expect, test } from '@playwright/test'
import { buildAndRun, closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const ANALYSED_WITHIN_MS = 90_000
let runPath = ''

async function panel(page: Page, name: string) {
  await page.getByRole('tab', { name }).click()
  return page.getByRole('tabpanel', { name })
}

async function drawnIn(page: Page, section: string, chart: string) {
  const card = page.getByRole('region', { name: section }).getByRole('region', { name: chart })
  await expect(card.getByRole('img', { name: chart }).first()).toBeVisible({ timeout: ANALYSED_WITHIN_MS })
  return card
}

test('every chart of a run sits once in the tab and section whose numbers it shows', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, 'the charted straddle')
  runPath = new URL(page.url()).pathname
  const statistics = await panel(page, 'Statistics')
  await expect(statistics.getByRole('table', { name: 'Is the edge real in numbers' })).toBeVisible({
    timeout: ANALYSED_WITHIN_MS,
  })
  await expect(statistics.getByRole('region', { name: 'Charts' })).toHaveCount(0)

  const overview = await panel(page, 'Overview')
  await expect(overview.getByRole('region', { name: 'Equity' }).getByRole('img', { name: 'Equity' })).toBeVisible()
  await expect(
    overview.getByRole('region', { name: 'Daily P&L' }).getByRole('img', { name: 'Daily P&L' }),
  ).toBeVisible()

  await panel(page, 'Performance')
  for (const chart of ['Calendar', 'Return histogram', 'Monthly P&L']) {
    const card = page.getByRole('region', { name: 'Returns' }).getByRole('region', { name: chart })
    await expect(card.getByRole('heading', { name: chart })).toBeVisible()
  }
  await drawnIn(page, 'Returns', 'Monthly P&L')
  await drawnIn(page, 'Trade statistics', 'MAE against MFE')
  await expect(
    page.getByRole('region', { name: 'Costs' }).getByRole('region', { name: 'From gross to net' }),
  ).toBeVisible()

  await panel(page, 'Risk')
  await drawnIn(page, 'Drawdowns', 'Underwater')
  expect(await page.getByRole('img', { name: 'Underwater' }).count()).toBe(1)

  const breakdowns = await panel(page, 'Breakdowns')
  await expect(breakdowns.getByRole('region', { name: 'Net P&L by dte' })).toBeVisible()
  await expect(
    breakdowns.getByRole('region', { name: 'DTE by weekday' }).getByRole('img', { name: 'DTE by weekday' }),
  ).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a chart no analysis has drawn says so, and offers the owner the analysis that draws it', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.route(`**/api/v1${runPath}`, async (route) => {
    const answer = await route.fetch()
    route.fulfill({ response: answer, json: { ...(await answer.json()), analyses: [] } })
  })
  await page.goto(runPath)
  await panel(page, 'Performance')
  const monthly = page.getByRole('region', { name: 'Returns' }).getByRole('region', { name: 'Monthly P&L' })
  await expect(monthly.getByText('Not drawn yet: the full analysis of this view draws it.')).toBeVisible()
  await monthly.getByRole('button', { name: 'Request the charts analysis' }).click()
  await expect(monthly.getByText(/^analysis requested/)).toBeVisible()
  await panel(page, 'Risk')
  await expect(page.getByRole('region', { name: 'Underwater' }).getByRole('img', { name: 'Underwater' })).toBeVisible()
})
