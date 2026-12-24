import { type Locator, type Page, expect, test } from '@playwright/test'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { VIEWPORT, chart, menuClosed } from './replayFrame'
import { SEEN_WITHIN_MS, leg, made, points, seekTo, since, straddle, watched } from './levelsMade'
import { closeTheSessionToday, signedInAsAdmin } from './support'

test.describe.configure({ mode: 'serial' })

const SHOTS = fileURLToPath(new URL('../../../.temp/e2e/chartlevels/shots/', import.meta.url))
const THEMES = ['dark', 'light'] as const
const ZONE_ALPHA = [20, 70]
const NEAR = 40

type Theme = (typeof THEMES)[number]

const TRAILED = straddle('the trailed call', {
  legs: [
    leg('ce_short', 'CE', { stop_loss: points(3_000), target: points(2_000), trailing: { x: points(900), y: points(500) } }),
    leg('pe_short', 'PE'),
  ],
})
const CROSSING = straddle('the trailing line', {
  exit_conditions: [{ expr: 'straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3)', exit: 'all' }],
})
const RUNGED = 'straddle("atm") crosses_above 1.02 * first_known(ema(straddle("atm"), 5), ema(straddle("atm"), 3), ema(straddle("atm"), 2))'
const LADDER_PAIR = straddle('the ladder on both sides', {
  timing: { entry: { between: ['09:20:00', '14:30:00'] }, exit_time: '15:15:00', no_reentry_after: null },
  entry: {
    type: 'condition_sides',
    max_entries: 2,
    books: 'per_side',
    sides: [
      { expr: 'time >= 09:20:00', open: ['pe_short'], exit_conditions: [{ expr: RUNGED, exit: 'all' }] },
      { expr: RUNGED, open: ['ce_short'] },
    ],
  },
})
const HANDED_OVER = straddle('the put then its call', {
  timing: { entry: { between: ['09:20:00', '14:30:00'] }, exit_time: '15:15:00', no_reentry_after: null },
  overall_risk: {
    stop_loss: { type: 'premium_pct', value: 50 },
    target: null,
    trailing: null,
    lock_and_trail: null,
    daily_limits: null,
    hybrid_stop_loss: null,
    check_on: { type: 'ltp' },
  },
  entry: {
    type: 'condition_sides',
    max_entries: 2,
    books: 'per_side',
    sides: [
      { expr: 'time >= 09:20:00', open: ['pe_short'], max_entries: 1, exit_conditions: [{ expr: 'time >= 10:00:00', exit: 'all' }] },
      { expr: 'time >= 10:00:00', open: ['ce_short'], max_entries: 1 },
    ],
  },
})
const BOOK = straddle('the stopped book', {
  overall_risk: {
    stop_loss: { type: 'mtm', value_paise: -150_000 },
    target: null,
    trailing: { x_paise: 5_000, y_paise: 2_000 },
    lock_and_trail: null,
    daily_limits: null,
    hybrid_stop_loss: null,
    check_on: { type: 'ltp' },
  },
})

const UNRULED = straddle('the book with no overall rule', {})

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

async function tintedPixels(page: Page, pane: Locator, variable: string) {
  const wanted = await colour(page, variable)
  return pane.evaluate(
    (node, { rgb, alpha, near }) => {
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
          if (close && pixels[at + 3] >= alpha[0] && pixels[at + 3] <= alpha[1]) {
            count += 1
          }
        }
      }
      return count
    },
    { rgb: wanted, alpha: ZONE_ALPHA, near: NEAR },
  )
}

async function chartOf(page: Page, at: number, label: string) {
  await chart(page, at).getByRole('combobox', { name: 'Chart of' }).selectOption({ label })
}

async function lineOn(page: Page, at: number, name: string) {
  await chart(page, at).getByRole('button', { name: /^Indicators/ }).click()
  await chart(page, at).getByRole('group', { name: 'Strategy lines' }).getByRole('checkbox', { name, exact: true }).check()
  await expect(chart(page, at).getByRole('button', { name: 'Indicators 1', exact: true })).toBeVisible()
  await menuClosed(page)
}

async function pointAlong(page: Page, pane: Locator, wanted: RegExp) {
  const area = await pane.boundingBox()
  if (area === null) {
    throw new Error('the chart is not on the page')
  }
  const tip = page.getByRole('tooltip')
  for (let y = 0.1; y < 0.95; y += 0.05) {
    for (let x = area.width * 0.95; x > area.width * 0.4; x -= area.width / 60) {
      await page.mouse.move(area.x + x, area.y + area.height * y)
      const told = (await tip.count()) > 0 ? ((await tip.first().textContent()) ?? '') : ''
      if (wanted.test(told)) {
        return told
      }
    }
  }
  return ''
}

test.beforeEach(async ({ page }) => {
  await page.setViewportSize(VIEWPORT)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
})

test('a trailed leg: its box steps at 09:24:12, reads its R:R, closes as trail, and lists its levels when pointed at', async ({ page }) => {
  test.setTimeout(150_000)
  await made(page, TRAILED)
  await watched(page, 'the trailed call')
  await chartOf(page, 1, 'CE at a strike')
  await seekTo(page, since('09:24:14'))
  const open = page.getByRole('list', { name: 'Open positions' })
  await expect(open.getByRole('listitem').filter({ hasText: 'NIFTY 25,000 CE' })).toContainText('stop ₹126.40, target ₹81.40, R:R 0.80', {
    timeout: SEEN_WITHIN_MS,
  })
  const pane = chart(page, 1).getByRole('img', { name: 'NIFTY 25,000 CE' })
  await expect.poll(() => tintedPixels(page, pane, '--chart-loss'), { timeout: SEEN_WITHIN_MS }).toBeGreaterThan(0)
  const told = await pointAlong(page, pane, /^Leg 1, sold/)
  expect(told).toContain('trailed 1 step from ₹131.40')
  expect(told).toContain('R:R 0.67 at entry, R:R 0.80 now')
  await seekTo(page, since('11:42:18'))
  const closed = page.getByRole('list', { name: 'Closed positions' })
  await expect(closed.getByRole('listitem').filter({ hasText: 'NIFTY 25,000 CE' })).toContainText(/out at ₹126\.90 at 11:42:17, trail/, {
    timeout: SEEN_WITHIN_MS,
  })
})

test('the trailing line: turned on in the Indicators menu, drawn on the ATM straddle, in force while a leg is open, its crossing marked at 13:59:59', async ({ page }) => {
  test.setTimeout(150_000)
  await made(page, CROSSING)
  await watched(page, 'the trailing line')
  await chartOf(page, 1, 'ATM straddle')
  await chart(page, 1).getByRole('group', { name: 'Timeframe' }).getByRole('button', { name: '1s' }).click()
  await seekTo(page, since('13:05:45'))
  const rows = chart(page, 1).getByRole('list', { name: "The strategy's lines" })
  await expect(rows).toHaveCount(0)
  await lineOn(page, 1, 'Exit 1: trailing line 1.02 * ema(…)')
  await expect(rows).toContainText('trailing line 1.02 * ema(straddle("atm"), 3) 199.78, in force', { timeout: SEEN_WITHIN_MS })
  await seekTo(page, since('14:00:01'))
  await expect(rows).toContainText('not in force', { timeout: SEEN_WITHIN_MS })
  const pane = chart(page, 1).getByRole('img', { name: 'NIFTY ATM straddle' })
  const told = await pointAlong(page, pane, /^Exit 1 fired/)
  expect(told).toBe('Exit 1 fired at 13:59:59 on its trailing line 1.02 * ema(straddle("atm"), 3) at 216.20')
})

test('one ladder read by two sides: one rungs checkbox on the ATM straddle, each line named by its side', async ({ page }) => {
  test.setTimeout(150_000)
  await made(page, LADDER_PAIR)
  await watched(page, 'the ladder on both sides')
  await chartOf(page, 1, 'ATM straddle')
  await seekTo(page, since('10:00:00'))
  await chart(page, 1).getByRole('button', { name: /^Indicators/ }).click()
  const lines = chart(page, 1).getByRole('group', { name: 'Strategy lines' })
  await expect(lines.locator('label')).toHaveText([
    'Side 2 entry: entry line 1.02 * first_known(…)',
    'Fibonacci rungs (2 to 5 s)',
    'Side 1 exit: trailing line 1.02 * first_known(…)',
  ])
  const clipped = await lines.locator('label > span:last-child').evaluateAll((names) => names.filter((name) => name.scrollWidth > name.clientWidth).length)
  expect(clipped).toBe(0)
  await lines.getByRole('checkbox', { name: 'Fibonacci rungs (2 to 5 s)', exact: true }).check()
  await expect(chart(page, 1).getByRole('button', { name: 'Indicators 1', exact: true })).toBeVisible()
})

test("each side's own book on Strategy MTM: the whole day, or one side's from 0 at its entry", async ({ page }) => {
  test.setTimeout(150_000)
  await made(page, HANDED_OVER)
  await watched(page, 'the put then its call')
  await chartOf(page, 1, 'Strategy MTM, gross')
  await seekTo(page, since('10:30:00'))
  const book = chart(page, 1).getByRole('combobox', { name: 'Book' })
  await expect(book.getByRole('option')).toHaveText(['Whole day', "Side 1's book", "Side 2's book"])
  await book.selectOption({ label: "Side 2's book" })
  await expect(chart(page, 1).getByRole('img', { name: "Strategy MTM, gross, side 2's book" })).toBeVisible()
  await book.selectOption({ label: 'Whole day' })
  await expect(chart(page, 1).getByRole('img', { name: 'Strategy MTM, gross' })).toBeVisible()
})

test("the book: an overall stop's box on Strategy MTM, its stop trailing below the base", async ({ page }) => {
  test.setTimeout(150_000)
  await made(page, BOOK)
  await watched(page, 'the stopped book')
  await chartOf(page, 1, 'Strategy MTM, gross')
  await seekTo(page, since('12:30:00'))
  const pane = chart(page, 1).getByRole('img', { name: 'Strategy MTM, gross' })
  await expect.poll(() => tintedPixels(page, pane, '--chart-loss'), { timeout: SEEN_WITHIN_MS }).toBeGreaterThan(0)
  const told = await pointAlong(page, pane, /^The book/)
  expect(told).toContain('stop ₹-1,420.00 of MTM, trailed 2 steps from ₹-1,500.00')
  expect(told).toContain('no target')
})

test("the book of a strategy with no overall rule: the P&L filled from zero in the chart pair, cut by a seek back", async ({ page }) => {
  test.setTimeout(150_000)
  await made(page, UNRULED)
  await watched(page, 'the book with no overall rule')
  await chartOf(page, 1, 'Strategy MTM, gross')
  const pane = chart(page, 1).getByRole('img', { name: 'Strategy MTM, gross' })
  await seekTo(page, since('14:30:00'))
  await expect.poll(() => tintedPixels(page, pane, '--chart-gain'), { timeout: SEEN_WITHIN_MS }).toBeGreaterThan(0)
  await expect.poll(() => tintedPixels(page, pane, '--chart-loss'), { timeout: SEEN_WITHIN_MS }).toBeGreaterThan(0)
  const told = await pointAlong(page, pane, /^The book/)
  expect(told).toContain('base ₹0.00')
  expect(told).toContain('of MTM so far')
  const change = chart(page, 1).locator('p [data-tone]')
  await expect(change).toHaveText(/^[+-][\d,]+\.\d{2}$/)
  await seekTo(page, since('09:19:59'))
  for (const side of ['--chart-gain', '--chart-loss']) {
    await expect.poll(() => tintedPixels(page, pane, side), { timeout: SEEN_WITHIN_MS }).toBe(0)
  }
})

test('a seek back cuts the boxes and lines at the second sought', async ({ page }) => {
  test.setTimeout(150_000)
  await made(page, { ...TRAILED, name: 'the trailed call again' })
  await watched(page, 'the trailed call again')
  const row = page.getByRole('list', { name: 'Open positions' }).getByRole('listitem').filter({ hasText: 'NIFTY 25,000 CE' })
  await seekTo(page, since('11:00:00'))
  await expect(row).toContainText('stop ₹126.40', { timeout: SEEN_WITHIN_MS })
  await seekTo(page, since('09:24:11'))
  await expect(row).toContainText('stop ₹131.40, target ₹81.40, R:R 0.67', { timeout: SEEN_WITHIN_MS })
  await expect(page.getByRole('list', { name: 'Closed positions' })).toHaveCount(0)
})

test('the look: the zones in the chart pair in both themes at 1280', async ({ page }) => {
  test.setTimeout(180_000)
  await made(page, { ...TRAILED, name: 'the trailed call in both themes' })
  await watched(page, 'the trailed call in both themes')
  await chartOf(page, 1, 'CE at a strike')
  await seekTo(page, since('09:24:14'))
  const pane = chart(page, 1).getByRole('img', { name: 'NIFTY 25,000 CE' })
  mkdirSync(SHOTS, { recursive: true })
  for (const theme of THEMES) {
    await inTheme(page, theme)
    await expect.poll(() => tintedPixels(page, pane, '--chart-loss'), { timeout: SEEN_WITHIN_MS }).toBeGreaterThan(0)
    await expect.poll(() => tintedPixels(page, pane, '--chart-gain'), { timeout: SEEN_WITHIN_MS }).toBeGreaterThan(0)
    await page.screenshot({ path: `${SHOTS}trailed-box-${theme}.png`, animations: 'disabled' })
  }
})
