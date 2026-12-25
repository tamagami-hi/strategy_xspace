import { type Locator, type Page, expect, test } from '@playwright/test'
import { askFor, buildAndRun, cellsOf, enterTheTestRate, fromTheMenu, shownAnalysis, signedInAsAdmin, startTheRun, openPart } from './support'

test.describe.configure({ mode: 'serial' })

const DAY = '2026-10-28'
const PARTS = [
  ['From time decay (theta)', 'time decay'],
  ['From direction (delta)', 'direction'],
  ['From movement (gamma)', 'movement'],
  ['From volatility (vega)', 'volatility'],
  ['From the prices filled at', 'prices filled at'],
  ['Not explained by these', 'not explained'],
] as const
const HELD = ['Time decay held (theta)', 'Direction held (delta)', 'Movement held (gamma)', 'Volatility held (vega)']
const SPLIT = 'Volatility and where profit came from'
const MOMENTS = ['open', 'entry', 'close']
const MEASURES = [
  'Volatility of calls less puts (risk reversal)',
  'Volatility of the wings over the middle (butterfly)',
  'Slope of volatility by strike',
]
const DRAWN = ['25-delta risk reversal', '25-delta butterfly', 'Slope']
const CAPITAL = '1000000'
const BENCHMARK = '1.5'
const PSR_ZERO = 'Chance that the true Sharpe ratio is above zero'
const PSR_BENCHMARK = 'Chance that it beats your benchmark Sharpe ratio'
const A_PERCENTAGE = /^\d+\.\d%$/
const A_MEDIAN = /^-?\d[\d.e-]* annualised/

function paiseOf(rupees: string) {
  const whole = Math.round(Number(rupees.replace(/[^\d.]/g, '')) * 100)
  return rupees.startsWith('-') ? -whole : whole
}

async function partsAdded(numbers: Locator) {
  const values = await Promise.all(PARTS.map(async ([part]) => (await cellsOf(numbers, part))[1]))
  return values.reduce((sum, value) => sum + paiseOf(value), 0)
}

async function figure(page: Page, name: string) {
  await page.getByRole('tab', { name: 'All figures' }).click()
  return (await cellsOf(page.getByRole('table', { name: 'Every figure' }), name))[1]
}

function grossFigure(page: Page) {
  return figure(page, 'Profit at the prices filled, before charges')
}

async function grossOfTheDay(page: Page) {
  await openPart(page, 'Days')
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
  const gross = await grossFigure(page)
  expect(await grossOfTheDay(page)).toBe(gross)

  const { analysis, numbers } = await shownAnalysis(page, 'attribution', SPLIT)
  expect(await partsAdded(numbers)).toBe(paiseOf(gross))
  const stack = analysis.getByRole('img', { name: 'Where each day’s profit came from' })
  for (const [, drawn] of PARTS) {
    await expect(stack).toContainText(drawn)
  }
  for (const held of HELD) {
    await expect(analysis.getByRole('img', { name: held })).toBeVisible()
  }
})

test("a range's attribution adds up to the range's gross", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the attributed range')
  const gross = await grossFigure(page)
  const { numbers } = await shownAnalysis(page, 'attribution', SPLIT)
  expect(await partsAdded(numbers)).toBe(paiseOf(gross))
})

test("the smile reads its nine medians and draws each moment's figure", async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the smiling straddle')
  const { analysis, numbers } = await askFor(page, 'smile', SPLIT)
  for (const moment of MOMENTS) {
    for (const measure of MEASURES) {
      const [, value, basis] = await cellsOf(numbers, `${measure} at the ${moment}, middle day`)
      expect(value, `${measure} at ${moment}`).toMatch(A_MEDIAN)
      expect(Number(basis), `${measure} at ${moment}`).toBeGreaterThan(0)
    }
    const drawn = analysis.getByRole('img', { name: `Volatility by strike at the ${moment}` })
    for (const measure of DRAWN) {
      await expect(drawn).toContainText(measure)
    }
  }
})

test('a benchmark set in run setup reads beside psr_0, named; a run without one says it needs one', async ({
  page,
}) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await buildAndRun(page, 'the benchmarked straddle', { capital: CAPITAL, benchmark: BENCHMARK })
  const zero = await figure(page, PSR_ZERO)
  const named = await figure(page, `${PSR_BENCHMARK} of ${BENCHMARK}`)
  expect(zero).toMatch(A_PERCENTAGE)
  expect(named).toMatch(A_PERCENTAGE)
  expect(Number.parseFloat(named)).toBeLessThan(Number.parseFloat(zero))

  await fromTheMenu(page, 'Strategies')
  await page
    .getByRole('link', { name: /^Set up a run of the benchmarked straddle/ })
    .first()
    .click()
  await startTheRun(page, { capital: CAPITAL })
  expect(await figure(page, PSR_BENCHMARK)).toBe('needs benchmark')
})
