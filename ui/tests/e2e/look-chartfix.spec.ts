import { type Locator, type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { buildAndRun, closeTheSessionToday, fromTheMenu, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/chartfix/shots/', import.meta.url))
const VIEWPORT = { width: 1280, height: 800 }
const THEMES = ['dark', 'light'] as const
const TABS = ['Overview', 'Performance', 'Risk', 'Breakdowns'] as const
const ANALYSED_WITHIN_MS = 90_000
const STRATEGY = 'the marked straddle'
const DAY = '2026-10-28'
const CAPTION = '▲ buy, ▼ sell; point at a mark for its fills'
const RUN_FILL = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2} (buy|sell) \d+, leg \d+, \S/
const REPLAY_FILL = /^\d{2}:\d{2}:\d{2} (bought|sold) \d+ at ₹[\d,]+\.\d{2}, leg \d+, \S/
const MORE = /^and \d+ more$/
const MOST_LINES = 7
const FIRST_POINT_WITHIN = 0.05
const DRAWN_WITHIN_MS = 30_000
let runPath = ''

type Theme = (typeof THEMES)[number]

interface Drawn {
  leftmost: number
  marks: number[]
}

async function inTheme(page: Page, theme: Theme) {
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
}

function colour(page: Page, name: string) {
  return page.evaluate((variable) => {
    const probe = document.createElement('span')
    probe.style.color = `var(${variable})`
    document.body.append(probe)
    const found = getComputedStyle(probe).color
    probe.remove()
    return found
  }, name)
}

async function drawn(page: Page, chart: Locator): Promise<Drawn> {
  const line = await colour(page, '--chart-series-1')
  const marks = [await colour(page, '--chart-gain'), await colour(page, '--chart-loss')]
  return chart.evaluate(
    (node, colours) => {
      const DASHED_PIECES = 10
      const channels = (rgb: string) => (rgb.match(/\d+/g) ?? []).slice(0, 3).map(Number)
      const [series, ...marked] = [colours.line, ...colours.marks].map(channels)
      const box = node.getBoundingClientRect()
      const panes = [...node.querySelectorAll('canvas')].filter((canvas) => {
        const shown = canvas.getBoundingClientRect()
        return shown.width > box.width / 2 && shown.height > box.height / 2
      })
      let leftmost = Number.POSITIVE_INFINITY
      const marks: number[] = []
      for (const canvas of panes) {
        const { width, height } = canvas
        const pixels = canvas.getContext('2d')?.getImageData(0, 0, width, height).data ?? new Uint8ClampedArray()
        const shown = canvas.getBoundingClientRect()
        const near = (at: number, wanted: number[]) =>
          pixels[at + 3] > 200 && wanted.reduce((sum, value, channel) => sum + Math.abs(pixels[at + channel] - value), 0) < 30
        for (let y = 0; y < height; y += 1) {
          const row: number[] = []
          for (let x = 0; x < width; x += 1) {
            const at = (y * width + x) * 4
            if (near(at, series)) {
              row.push(x)
            }
            if (marked.some((wanted) => near(at, wanted))) {
              marks.push(shown.left - box.left + (x * shown.width) / width)
            }
          }
          const pieces = row.filter((x, place) => place === 0 || x - row[place - 1] > 1).length
          if (row.length > 0 && pieces <= DASHED_PIECES) {
            leftmost = Math.min(leftmost, row[0] / width)
          }
        }
      }
      return { leftmost, marks }
    },
    { line, marks },
  )
}

async function drawnWhen(page: Page, chart: Locator, what: string, held: (found: Drawn) => boolean): Promise<Drawn> {
  const holds = async () => held(await drawn(page, chart))
  await expect.poll(holds, { message: what, timeout: DRAWN_WITHIN_MS }).toBe(true)
  return drawn(page, chart)
}

async function pointAtAMark(page: Page, chart: Locator, marks: number[]) {
  await chart.scrollIntoViewIfNeeded()
  const box = await chart.boundingBox()
  expect(box, 'the chart is on the page').not.toBeNull()
  const frame = box ?? { x: 0, y: 0, width: 0, height: 0 }
  const at = marks[Math.floor(marks.length / 2)]
  await page.mouse.move(frame.x + at, frame.y + frame.height / 2)
  const tip = page.getByRole('tooltip')
  await expect(tip).toBeVisible()
  const shown = await tip.boundingBox()
  expect(shown && shown.x >= frame.x && shown.x + shown.width <= frame.x + frame.width, 'the tooltip stays in the chart').toBe(
    true,
  )
  expect(shown && shown.y >= frame.y && shown.y + shown.height <= frame.y + frame.height, 'the tooltip stays in the chart').toBe(
    true,
  )
  return (await tip.locator(':scope > div').allInnerTexts()).map((line) => line.trim())
}

function readAsFills(lines: string[], fill: RegExp) {
  expect(lines.length).toBeGreaterThan(0)
  expect(lines.length).toBeLessThanOrEqual(MOST_LINES)
  lines.forEach((line, at) => expect(line).toMatch(at === MOST_LINES - 1 ? MORE : fill))
}

async function everyChartDrawn(place: Locator) {
  const drawnAll = () =>
    place.evaluate((node) =>
      [...node.querySelectorAll('div[role="img"]')].every(
        (each) => each.classList.contains('js-plotly-plot') || each.querySelector('canvas') !== null,
      ),
    )
  await expect.poll(drawnAll, { timeout: DRAWN_WITHIN_MS }).toBe(true)
}

async function shot(page: Page, name: string, theme: Theme) {
  await page.waitForLoadState('networkidle')
  await everyChartDrawn(page.locator('main'))
  await page.evaluate(() => document.fonts.ready)
  mkdirSync(SHOTS, { recursive: true })
  await page.evaluate(() => window.scrollTo(0, 0))
  const height = await page.evaluate(() => document.documentElement.scrollHeight)
  await page.setViewportSize({ width: VIEWPORT.width, height: Math.max(height, VIEWPORT.height) })
  await page.evaluate(() => new Promise((settled) => requestAnimationFrame(() => requestAnimationFrame(settled))))
  await page.screenshot({ path: `${SHOTS}${name}-${theme}.png`, animations: 'disabled' })
  await page.setViewportSize(VIEWPORT)
}

test.beforeEach(async ({ page }) => {
  await page.setViewportSize(VIEWPORT)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})

test('the marked straddle runs and is analysed', async ({ page }) => {
  test.setTimeout(180_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, STRATEGY, { slippage: '' })
  runPath = new URL(page.url()).pathname
  await page.getByRole('tab', { name: 'Performance' }).click()
  const monthly = page.getByRole('region', { name: 'Returns' }).getByRole('region', { name: 'Monthly P&L' })
  await expect(monthly.getByRole('img', { name: 'Monthly P&L' }).first()).toBeVisible({ timeout: ANALYSED_WITHIN_MS })
})

test("the run's equity fills its width from its first point and lists a mark's fills on pointing, in both themes at 1280", async ({
  page,
}) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await page.goto(runPath)
  for (const theme of THEMES) {
    await inTheme(page, theme)
    await page.getByRole('tab', { name: 'Overview' }).click()
    const equity = page.getByRole('region', { name: 'Equity' })
    await expect(equity.getByText(CAPTION)).toBeVisible()
    const chart = equity.getByRole('img', { name: 'Equity' })
    await page.mouse.move(0, 0)
    const started = (each: Drawn) => each.leftmost < FIRST_POINT_WITHIN && each.marks.length > 0
    const found = await drawnWhen(page, chart, `the curve and its fills are drawn in ${theme}`, started)
    expect(found.leftmost, `the curve starts at the left edge in ${theme}`).toBeLessThan(FIRST_POINT_WITHIN)
    expect(found.marks.length, `the fills are marked in ${theme}`).toBeGreaterThan(0)
    readAsFills(await pointAtAMark(page, chart, found.marks), RUN_FILL)
    await equity.screenshot({ path: `${SHOTS}equity-tooltip-${theme}.png` })
    await page.mouse.move(0, 0)
    await expect(page.getByRole('tooltip')).toHaveCount(0)
    for (const tab of TABS) {
      await page.getByRole('tab', { name: tab }).click()
      await expect(page.getByRole('tabpanel', { name: tab })).toBeVisible()
      await shot(page, tab.toLowerCase(), theme)
    }
    await expect(page.getByRole('alert')).toHaveCount(0)
  }
})

test('the home and the replay draw their marks in the chart palette, in both themes at 1280', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  for (const theme of THEMES) {
    await inTheme(page, theme)
    await fromTheMenu(page, 'Home')
    await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible()
    await shot(page, 'home', theme)
    await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
    await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: `${STRATEGY} (NIFTY)` })
    await page.getByRole('button', { name: 'Watch the day' }).click()
    await expect(page.getByRole('timer', { name: 'Replay clock' })).toBeVisible()
    await page.getByRole('slider', { name: 'Seek' }).focus()
    await page.keyboard.press('End')
    await expect(page.getByRole('status', { name: 'End of the day' })).toBeVisible({ timeout: 30_000 })
    const panel = page.getByRole('region', { name: 'Chart 1' })
    await panel.getByRole('button', { name: '1s', exact: true }).click()
    const fit = panel.getByRole('button', { name: 'Fit' })
    if ((await fit.getAttribute('aria-pressed')) !== 'true') {
      await fit.click()
    }
    await expect(fit).toHaveAttribute('aria-pressed', 'true')
    const chart = panel.getByRole('img', { name: 'NIFTY spot' })
    await page.mouse.move(0, 0)
    const marked = (each: Drawn) => each.marks.length > 0
    const found = await drawnWhen(page, chart, `the replay's fills are drawn in ${theme}`, marked)
    expect(found.marks.length, `the replay's fills are marked in ${theme}`).toBeGreaterThan(0)
    readAsFills(await pointAtAMark(page, chart, found.marks), REPLAY_FILL)
    await panel.screenshot({ path: `${SHOTS}replay-tooltip-${theme}.png` })
    await page.mouse.move(0, 0)
    await shot(page, 'replay', theme)
  }
})
