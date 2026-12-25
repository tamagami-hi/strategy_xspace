import { type Locator, type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { pixelsIn } from './chartPixels'
import { buildAndRun, closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/profitchart/shots/', import.meta.url))
const DESK = { width: 1440, height: 900 }
const PHONE = { width: 390, height: 844 }
const THEMES = ['dark', 'light'] as const
const CURVE = '--chart-series-1'
const BUYS = '--chart-gain'
const DRAWN_WITHIN_MS = 30_000
const FILLS_PATH = /\/api\/v1\/runs\/[^/]+\/fills\?/
const EQUITY_PATH = /\/api\/v1\/runs\/[^/]+\/equity\?/
const PAGE_ROWS = 500
const MADE_UP = 1200
const APART_MS = 10_000
const ZOOM_IN = 'Zoom in to see the fills'
const MOST_TURNS = 120
const IN_FROM_THE_LEFT = 300
const STEP = 12
const PLOT_SHARE = 0.75
let runPath = ''

interface Point {
  ts: number
  date: string
}

function profit(page: Page) {
  const card = page.getByRole('region', { name: 'Profit so far, day by day' })
  return { card, chart: card.getByRole('img', { name: 'Equity' }), percent: card.getByRole('button', { name: 'Percent of the capital' }) }
}

async function drawnIn(page: Page, chart: Locator, variable: string) {
  await expect.poll(() => pixelsIn(page, chart, variable), { message: `${variable} is drawn`, timeout: DRAWN_WITHIN_MS }).toBeGreaterThan(0)
}

async function madeUpRun(page: Page) {
  await page.route(EQUITY_PATH, async (route) => {
    const answer = (await (await route.fetch()).json()) as { points: Point[] }
    const [first] = answer.points
    const points = Array.from({ length: 2 * MADE_UP }, (_, at) => ({
      ts: first.ts + at * (APART_MS / 2),
      date: first.date,
      equity_paise: Math.round(Math.sin(at / 60) * 500_000) + at * 400,
    }))
    await route.fulfill({ json: { ...answer, points } })
  })
  await page.route(FILLS_PATH, async (route) => {
    const at = Number(new URL(route.request().url()).searchParams.get('cursor') ?? 0)
    const answer = await route.fetch({ url: route.request().url().replace(/&cursor=\d+/, '') })
    const [first] = ((await answer.json()) as { items: Point[] }).items
    const end = Math.min(at + PAGE_ROWS, MADE_UP)
    const items = Array.from({ length: end - at }, (_, row) => {
      const id = at + row
      return { ...first, fill_id: id, ts: first.ts + id * APART_MS, side: id % 2 === 0 ? 'sell' : 'buy' }
    })
    await route.fulfill({ json: { view: 'base', items, next_cursor: end < MADE_UP ? String(end) : null, total: MADE_UP } })
  })
}

async function turnUntil(page: Page, chart: Locator, x: number, by: number, held: () => Promise<boolean>) {
  await chart.scrollIntoViewIfNeeded()
  const box = (await chart.boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 }
  await page.mouse.move(box.x + x, box.y + box.height / 2)
  for (let turn = 0; turn < MOST_TURNS && !(await held()); turn += 1) {
    await page.mouse.wheel(0, by)
    await page.evaluate(() => new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(drawn))))
  }
  expect(await held()).toBe(true)
}

test('the profit is drawn in rupees or as a percentage of the capital, and the choice outlives the page (UI-31)', async ({ page }) => {
  test.setTimeout(120_000)
  mkdirSync(SHOTS, { recursive: true })
  await page.setViewportSize(DESK)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, 'the straddle in percent', { slippage: '', capital: '300000' })
  runPath = new URL(page.url()).pathname
  const { card, chart, percent } = profit(page)
  await expect(card).toContainText('The running total in rupees.')
  await percent.focus()
  await page.keyboard.press('Enter')
  await expect(percent).toHaveAttribute('aria-pressed', 'true')
  await page.reload()
  await expect(percent).toHaveAttribute('aria-pressed', 'true')
  await expect(card).toContainText('The running total as a percentage of the capital, ₹3,00,000.')
  for (const theme of THEMES) {
    await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
    for (const size of [DESK, PHONE]) {
      await page.setViewportSize(size)
      await drawnIn(page, chart, CURVE)
      await card.screenshot({ path: `${SHOTS}percent-${theme}-${size.width}.png` })
    }
    await page.setViewportSize(DESK)
  }
  await card.getByRole('button', { name: 'Rupees' }).click()
  await page.reload()
  await expect(card).toContainText('The running total in rupees.')
})

test('more fills than can be told apart are drawn once zoomed in, and go again zoomed out', async ({ page }) => {
  test.setTimeout(120_000)
  await page.setViewportSize(DESK)
  await madeUpRun(page)
  await signedInAsAdmin(page)
  await page.goto(runPath)
  const { card, chart } = profit(page)
  await expect(card.getByText(ZOOM_IN)).toBeVisible()
  await expect(card.getByText(/^Marked from|^Reading/)).toHaveCount(0)
  await drawnIn(page, chart, CURVE)
  expect(await pixelsIn(page, chart, BUYS), 'no arrow is drawn over the whole run').toBe(0)
  const tall = (await card.boundingBox())?.height
  await turnUntil(page, chart, IN_FROM_THE_LEFT, -300, async () => (await pixelsIn(page, chart, BUYS)) > 0)
  await expect(card.getByText(ZOOM_IN)).toHaveCount(0)
  await drawnIn(page, chart, CURVE)
  expect((await card.boundingBox())?.height, 'the card keeps its height').toBe(tall)
  await card.screenshot({ path: `${SHOTS}zoomed-in.png` })
  await turnUntil(page, chart, IN_FROM_THE_LEFT, 300, async () => (await pixelsIn(page, chart, BUYS)) === 0)
  await expect(card.getByText(ZOOM_IN)).toBeVisible()
})

test('pointing at the chart neither hides the curve under the shaded fall nor widens the page, on a desk and on a phone', async ({ page }) => {
  await signedInAsAdmin(page)
  await page.goto(runPath)
  const { chart } = profit(page)
  for (const size of [DESK, PHONE]) {
    await page.setViewportSize(size)
    await chart.scrollIntoViewIfNeeded()
    await page.mouse.move(0, 0)
    await drawnIn(page, chart, CURVE)
    const away = await pixelsIn(page, chart, CURVE)
    const box = (await chart.boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 }
    let listed = 0
    for (let x = STEP; x < box.width * PLOT_SHARE; x += STEP) {
      await page.mouse.move(box.x + x, box.y + box.height / 2)
      await page.evaluate(() => new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(drawn))))
      expect(await pixelsIn(page, chart, CURVE), `the curve stays under the pointer at ${x} of ${size.width}`).toBeGreaterThan(away / 2)
      const tip = await page.evaluate(() => {
        const { left, right, top, bottom } = document.querySelector('[role=tooltip][data-across]')?.getBoundingClientRect() ?? {}
        return { left, right, top, bottom, over: document.documentElement.scrollWidth - document.documentElement.clientWidth }
      })
      expect(tip.over, `no wider than the screen at ${x} of ${size.width}`).toBe(0)
      if (tip.left !== undefined && tip.right !== undefined && tip.top !== undefined && tip.bottom !== undefined) {
        listed += 1
        expect(tip.left, `the fills start in the chart at ${x} of ${size.width}`).toBeGreaterThanOrEqual(box.x - 1)
        expect(tip.right, `the fills end in the chart at ${x} of ${size.width}`).toBeLessThanOrEqual(box.x + box.width + 1)
        expect(tip.top, `the fills begin below the chart's top at ${x} of ${size.width}`).toBeGreaterThanOrEqual(box.y - 1)
        expect(tip.bottom, `the fills end above the chart's foot at ${x} of ${size.width}`).toBeLessThanOrEqual(box.y + box.height + 1)
      }
    }
    expect(listed, `fills are listed at ${size.width}`).toBeGreaterThan(0)
  }
})
