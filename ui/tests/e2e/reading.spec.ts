import { type Locator, type Page, expect, test } from '@playwright/test'
import { askFor, buildAndRun, cellsOf, enterTheTestRate, fromTheMenu, shownAnalysis, signedInAsAdmin, startTheRun, tile } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const PARTS = ['Delta', 'Gamma', 'Theta', 'Vega', 'Execution', 'Residual']
const MOMENTS = ['open', 'entry', 'close']
const MEASURES = ['Risk reversal', 'Butterfly', 'Smile slope']
const DRAWN = ['25-delta risk reversal', '25-delta butterfly', 'Slope']
const CAPITAL = '1000000'
const BENCHMARK = '1.5'
const PSR_ZERO = 'Probabilistic Sharpe against zero'
const PSR_BENCHMARK = 'Probabilistic Sharpe against your benchmark'
const A_PERCENTAGE = /^\d+\.\d%$/
const A_MEDIAN = /^-?\d[\d.e-]* annualised/

function paiseOf(rupees: string) {
  const whole = Math.round(Number(rupees.replace(/[^\d.]/g, '')) * 100)
  return rupees.startsWith('-') ? -whole : whole
}

async function partsAdded(numbers: Locator) {
  const values = await Promise.all(PARTS.map(async (part) => (await cellsOf(numbers, `${part} P&L`))[1]))
  return values.reduce((sum, value) => sum + paiseOf(value), 0)
}

async function grossTile(page: Page) {
  await page.getByRole('tab', { name: 'Performance' }).click()
  return tile(page, 'Gross P&L')
}

async function grossOfTheDay(page: Page) {
  await page.getByRole('tab', { name: 'Days' }).click()
  const days = page.getByRole('region', { name: 'Days' })
  const headers = await days.getByRole('columnheader').allTextContents()
  const cells = await cellsOf(days, DAY)
  return cells[headers.indexOf('Gross')]
}

test("a day's attribution reads its parts, and they add up to the day's gross", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await enterTheTestRate(page)
  await buildAndRun(page, 'the attributed straddle', { from: DAY, to: DAY })
  const gross = await grossTile(page)
  expect(await grossOfTheDay(page)).toBe(gross)

  const { analysis, numbers } = await shownAnalysis(page, 'attribution', 'Options')
  expect(await partsAdded(numbers)).toBe(paiseOf(gross))
  const stack = analysis.getByRole('img', { name: 'P&L by Greek' })
  for (const part of PARTS) {
    await expect(stack).toContainText(part.toLowerCase())
  }
  await expect(analysis.getByRole('img', { name: 'The book' })).toBeVisible()
})

test("a range's attribution adds up to the range's gross", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the attributed range')
  const gross = await grossTile(page)
  const { numbers } = await shownAnalysis(page, 'attribution', 'Options')
  expect(await partsAdded(numbers)).toBe(paiseOf(gross))
})

test("the smile reads its nine medians and draws each moment's figure", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the smiling straddle')
  const { analysis, numbers } = await askFor(page, 'smile', 'Options')
  for (const moment of MOMENTS) {
    for (const measure of MEASURES) {
      const [, value, basis] = await cellsOf(numbers, `${measure} at the ${moment}, median`)
      expect(value, `${measure} at ${moment}`).toMatch(A_MEDIAN)
      expect(Number(basis), `${measure} at ${moment}`).toBeGreaterThan(0)
    }
    const figure = analysis.getByRole('img', { name: `The smile at the ${moment}` })
    for (const measure of DRAWN) {
      await expect(figure).toContainText(measure)
    }
  }
})

test('a benchmark set in run setup reads beside psr_0, named; a run without one says it needs one', async ({
  page,
}) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the benchmarked straddle', { capital: CAPITAL, benchmark: BENCHMARK })
  await page.getByRole('tab', { name: 'Statistics' }).click()
  const zero = await tile(page, PSR_ZERO)
  const named = await tile(page, `${PSR_BENCHMARK} of ${BENCHMARK}`)
  expect(zero).toMatch(A_PERCENTAGE)
  expect(named).toMatch(A_PERCENTAGE)
  expect(Number.parseFloat(named)).toBeLessThan(Number.parseFloat(zero))

  await fromTheMenu(page, 'Strategies')
  await page
    .getByRole('link', { name: /^Set up a run of the benchmarked straddle/ })
    .first()
    .click()
  await startTheRun(page, { capital: CAPITAL })
  await page.getByRole('tab', { name: 'Statistics' }).click()
  expect(await tile(page, PSR_BENCHMARK)).toBe('needs benchmark')
})
