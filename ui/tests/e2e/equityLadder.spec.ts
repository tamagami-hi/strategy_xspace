import { type Locator, type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { buildAndRun, closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/equityladder/shots/', import.meta.url))
const VIEWPORT = { width: 1280, height: 800 }
const THEMES = ['dark', 'light'] as const
const LADDER = 'Fibonacci ladder'
const LINE = '--chart-series-7'
const CURVE = '--chart-series-1'
const SHORTEST_EMA = '--chart-sequential-2'
const NEAR = 30
const OPAQUE = 200
const DRAWN_WITHIN_MS = 30_000
let runPath = ''

type Theme = (typeof THEMES)[number]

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

async function pixelsIn(page: Page, chart: Locator, variable: string) {
  const wanted = await colour(page, variable)
  return chart.evaluate(
    (node, { rgb, near, opaque }) => {
      const target = (rgb.match(/\d+/g) ?? []).slice(0, 3).map(Number)
      const box = node.getBoundingClientRect()
      let count = 0
      for (const canvas of node.querySelectorAll('canvas')) {
        const shown = canvas.getBoundingClientRect()
        if (shown.width < box.width / 2 || shown.height < box.height / 2) {
          continue
        }
        const pixels = canvas.getContext('2d')?.getImageData(0, 0, canvas.width, canvas.height).data ?? new Uint8ClampedArray()
        for (let at = 0; at < pixels.length; at += 4) {
          const close = target.reduce((sum, value, channel) => sum + Math.abs(pixels[at + channel] - value), 0) < near
          if (close && pixels[at + 3] > opaque) {
            count += 1
          }
        }
      }
      return count
    },
    { rgb: wanted, near: NEAR, opaque: OPAQUE },
  )
}

async function drawnIn(page: Page, chart: Locator, variable: string, what: string) {
  await expect.poll(() => pixelsIn(page, chart, variable), { message: what, timeout: DRAWN_WITHIN_MS }).toBeGreaterThan(0)
}

test.beforeEach(async ({ page }) => {
  await page.setViewportSize(VIEWPORT)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})

test('the laddered straddle runs', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await buildAndRun(page, 'the laddered straddle', { slippage: '' })
  runPath = new URL(page.url()).pathname
})

test("the run's equity offers the Fibonacci ladder alone, off until ticked, and draws it on the curve in both themes at 1280 (UI-22)", async ({
  page,
}) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  mkdirSync(SHOTS, { recursive: true })
  for (const theme of THEMES) {
    await page.goto(runPath)
    await inTheme(page, theme)
    await page.getByRole('tab', { name: 'Summary' }).click()
    const equity = page.getByRole('region', { name: 'Profit so far, day by day' })
    const chart = equity.getByRole('img', { name: 'Equity' })
    const indicators = equity.getByRole('button', { name: /^Indicators/ })
    await page.mouse.move(0, 0)
    await drawnIn(page, chart, CURVE, `the curve is drawn in ${theme}`)
    await expect(indicators).toHaveText('Indicators')
    expect(await pixelsIn(page, chart, LINE), `no ladder line before it is ticked in ${theme}`).toBe(0)
    await indicators.click()
    const menu = equity.getByRole('group', { name: 'Indicators shown' })
    await expect(menu.getByRole('checkbox')).toHaveCount(1)
    await expect(menu.getByRole('checkbox', { name: LADDER })).not.toBeChecked()
    await expect(menu.getByRole('spinbutton')).toHaveCount(0)
    await menu.getByRole('checkbox', { name: LADDER }).check()
    const [opened, card] = [await menu.boundingBox(), await equity.boundingBox()]
    expect(opened && card && opened.x >= card.x && opened.x + opened.width <= card.x + card.width, `the menu stays in the card in ${theme}`).toBe(true)
    await equity.screenshot({ path: `${SHOTS}equity-menu-${theme}.png` })
    await page.keyboard.press('Escape')
    await expect(indicators).toHaveText('Indicators 1')
    await page.mouse.move(0, 0)
    await drawnIn(page, chart, LINE, `the ladder line is drawn in ${theme}`)
    await drawnIn(page, chart, SHORTEST_EMA, `the 8-point EMA is drawn in ${theme}`)
    await equity.screenshot({ path: `${SHOTS}equity-ladder-${theme}.png` })
    await expect(page.getByRole('alert')).toHaveCount(0)
  }
})
