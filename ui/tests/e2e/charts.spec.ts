import { type Locator, type Page, expect, test } from '@playwright/test'
import { buildAndRun, closeTheSessionToday, signedInAsAdmin, openPart, analysedInFull } from './support'

test.describe.configure({ mode: 'serial' })

const ANALYSED_WITHIN_MS = 90_000
const THEMES = ['light', 'dark'] as const
const DESKTOP = { width: 1280, height: 800 }
const PAIRS = 'Days to expiry and weekday together'
const SPREAD = 'How the days are spread'
const UNDER = 'Below the best so far'
const SEEN_FROM_AFAR = 0.1
let runPath = ''

async function panel(page: Page, name: string) {
  await page.getByRole('tab', { name }).click()
  return page.getByRole('tabpanel', { name })
}

async function drawnIn(page: Page, section: string, chart: string, titled = chart) {
  const card = page.getByRole('region', { name: section, exact: true }).getByRole('region', { name: titled, exact: true })
  await expect(card.getByRole('img', { name: chart }).first()).toBeVisible({ timeout: ANALYSED_WITHIN_MS })
  return card
}

async function tallestBar(bars: Locator) {
  return bars.evaluate((group) => {
    const height = (node: Element) => node.getBoundingClientRect().height
    return Math.max(...[...group.querySelectorAll('[data-tone]')].map(height)) / height(group)
  })
}

test('every chart of a run sits once, on the tab that asks about it', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, 'the charted straddle')
  runPath = new URL(page.url()).pathname
  await analysedInFull(page)
  const others = page.getByRole('region', { name: 'Analyses' }).getByRole('region', { name: 'Charts', exact: true })
  await expect(others.getByRole('img', { name: PAIRS, exact: true })).toBeVisible({ timeout: ANALYSED_WITHIN_MS })
  expect(await page.getByRole('img', { name: PAIRS, exact: true }).count()).toBe(1)

  const summary = await panel(page, 'Summary')
  await expect(
    summary.getByRole('region', { name: 'Profit so far, day by day' }).getByRole('img', { name: 'Equity' }),
  ).toBeVisible()
  for (const chart of ['Profit by month', 'Profit by week']) {
    const bars = summary.getByRole('group', { name: chart })
    await expect(bars.getByRole('button').first()).toBeVisible()
    expect(await tallestBar(bars), `${chart}: the tallest bar stands up`).toBeGreaterThan(SEEN_FROM_AFAR)
  }

  await openPart(page, 'Days')
  await expect(page.getByRole('region', { name: 'Calendar' }).getByRole('img', { name: 'Calendar of daily P&L' })).toBeVisible()
  await openPart(page, 'Paths and exits')
  await drawnIn(page, 'Paths and exits', 'How far each trade went against you and for you')

  await panel(page, 'When it works')
  await drawnIn(page, 'Days to expiry', 'By days to expiry, the average trade', 'The average trade')

  await panel(page, 'Risk and confidence')
  await expect(page.getByRole('region', { name: SPREAD }).getByRole('img', { name: 'Return histogram' })).toBeVisible()
  await drawnIn(page, 'How far it fell', UNDER)
  expect(await page.getByRole('img', { name: UNDER }).count()).toBe(1)

  await panel(page, 'Costs and margin')
  await drawnIn(page, 'What trading cost', 'From before costs to the net profit')
  await drawnIn(page, 'Slippage', 'The profit at other slippage percentages')
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a tab whose charts no analysis has drawn says so once, and offers the owner the analysis that draws them', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.route(`**/api/v1${runPath}`, async (route) => {
    const answer = await route.fetch()
    route.fulfill({ response: answer, json: { ...(await answer.json()), analyses: [] } })
  })
  await page.goto(runPath)
  await panel(page, 'Risk and confidence')
  await expect(page.getByRole('region', { name: UNDER }).getByRole('img', { name: UNDER })).toBeVisible()
  const costs = await panel(page, 'Costs and margin')
  await expect(costs.getByText('Not drawn yet: the full analysis of this view draws it.')).toHaveCount(1)
  await costs.getByRole('button', { name: 'Request the charts analysis' }).click()
  await expect(costs.getByText(/^analysis requested/)).toBeVisible()
})

async function chosen(page: Page, theme: (typeof THEMES)[number]) {
  await page.evaluate((each) => {
    document.documentElement.dataset.theme = each
  }, theme)
  return page.evaluate(() => {
    const style = getComputedStyle(document.documentElement)
    const read = (name: string) => style.getPropertyValue(name).trim()
    return { first: read('--chart-series-1'), loss: read('--chart-diverging-1'), mono: read('--font-mono') }
  })
}

async function drawnWith(plot: Locator) {
  return plot.evaluate((node) => {
    const drawn = node as unknown as {
      layout: { title?: { text?: string }; xaxis: { title: { text: string } } }
      _fullLayout: { colorway: string[]; xaxis: { tickfont: { family: string } } }
      _fullData: { marker?: { color?: unknown }; colorscale?: [number, string][] }[]
    }
    return {
      colorway: drawn._fullLayout.colorway[0],
      family: drawn._fullLayout.xaxis.tickfont.family,
      title: drawn.layout.title?.text ?? '',
      across: drawn.layout.xaxis.title.text,
      marker: drawn._fullData[0]?.marker?.color,
      scale: drawn._fullData[0]?.colorscale?.[0]?.[1],
    }
  })
}

test("the run's own and worker charts redraw in each theme's palette and fonts, keeping their words", async ({ page }) => {
  await page.setViewportSize(DESKTOP)
  await signedInAsAdmin(page)
  await page.goto(runPath)
  const histogram = page.getByRole('img', { name: 'Return histogram', exact: true })
  const pairs = page.getByRole('img', { name: PAIRS, exact: true })
  await analysedInFull(page)
  await expect(pairs).toHaveClass(/js-plotly-plot/, { timeout: ANALYSED_WITHIN_MS })
  const words = (await drawnWith(pairs)).across
  expect(words).not.toBe('')
  for (const theme of THEMES) {
    const expected = await chosen(page, theme)
    await expect.poll(async () => (await drawnWith(pairs)).scale, { message: `${PAIRS} in ${theme}` }).toBe(expected.loss)
    const drawn = await drawnWith(pairs)
    expect(drawn.colorway, `the worker's figure takes the ${theme} palette`).toBe(expected.first)
    expect(drawn.family, `ticks in the ${theme} theme's figures font`).toBe(expected.mono)
    expect(drawn.across, "the worker's figure keeps its axes' words").toBe(words)
    expect(drawn.title, 'the card alone gives the title').toBe('')
  }
  await panel(page, 'Risk and confidence')
  await expect(histogram).toHaveClass(/js-plotly-plot/, { timeout: ANALYSED_WITHIN_MS })
  for (const theme of THEMES) {
    const expected = await chosen(page, theme)
    await expect.poll(async () => (await drawnWith(histogram)).marker, { message: `the histogram in ${theme}` }).toBe(expected.first)
  }
  await expect(page.getByRole('alert')).toHaveCount(0)
})
