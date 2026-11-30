import { type Page, expect, test } from '@playwright/test'
import { leg, made, points, seekTo, since, straddle, watched } from './levelsMade'
import { DAY, PRICE_AXIS, chart, paintedOn, watchPaintedTexts } from './replayFrame'
import { closeTheSessionToday, signedInAsAdmin } from './support'

const SIZES = [
  { width: 1280, height: 800 },
  { width: 1280, height: 1200 },
] as const
const THEMES = ['dark', 'light'] as const
const SETTLE_MS = 2_000
const FIRST_PAINT_WITHIN_MS = 20_000
const READ_EVERY_MS = 50
const SPOT_FLOOR = 0.005
const LABELS_WITHIN_FLOOR = 0.8

interface Look {
  height: number
  labels: string[]
}

const TRAILED = straddle('the first-draw call', {
  legs: [leg('ce_short', 'CE', { stop_loss: points(3_000), target: points(2_000) }), leg('pe_short', 'PE')],
})

async function lookOf(page: Page): Promise<Look> {
  const pane = chart(page, 1).locator('[role="img"]').first()
  if ((await pane.count()) === 0) {
    return { height: -1, labels: [] }
  }
  const height = Math.round(((await pane.boundingBox())?.height ?? -1) * 10) / 10
  return { height, labels: await paintedOn(page, 1, PRICE_AXIS) }
}

async function firstAndSettled(page: Page, act: () => Promise<void>) {
  const before = (await lookOf(page)).labels.join(' ')
  await act()
  let first = await lookOf(page)
  const started = Date.now()
  const fresh = () => first.labels.length > 0 && first.labels.join(' ') !== before
  while (Date.now() - started < FIRST_PAINT_WITHIN_MS && !fresh()) {
    await page.waitForTimeout(READ_EVERY_MS)
    first = await lookOf(page)
  }
  await page.waitForTimeout(SETTLE_MS)
  return { first, settled: await lookOf(page) }
}

function spanOf(labels: readonly string[]) {
  const prices = labels.map((label) => Number(label.replaceAll(',', ''))).filter((price) => Number.isFinite(price))
  return { span: Math.max(...prices) - Math.min(...prices), middle: (Math.max(...prices) + Math.min(...prices)) / 2 }
}

async function pickTheme(page: Page, theme: string) {
  await page.getByRole('banner').getByLabel('Theme').selectOption(theme)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
}

test.describe.configure({ mode: 'serial' })

test.beforeEach(async ({ page }) => {
  await watchPaintedTexts(page)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
})

for (const size of SIZES) {
  for (const theme of THEMES) {
    test(`the replay's first draw is its settled one at ${size.width} by ${size.height}, ${theme}`, async ({ page }) => {
      test.setTimeout(150_000)
      await page.setViewportSize(size)
      await pickTheme(page, theme)
      const opened = await firstAndSettled(page, async () => {
        await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
        await page.getByRole('button', { name: 'Watch the day' }).click()
      })
      expect(opened.settled, 'opening a day').toEqual(opened.first)
      const sought = await firstAndSettled(page, async () => {
        const slider = page.getByRole('slider', { name: 'Seek' })
        const from = Number(await slider.getAttribute('min'))
        await slider.fill(String(from + since('09:24:14') * 1000))
        await slider.press('Shift')
      })
      expect(sought.settled, 'a seek').toEqual(sought.first)
      const { span, middle } = spanOf(sought.first.labels)
      expect(span, 'three flat bars do not stretch the spot chart to its full height').toBeGreaterThan(middle * SPOT_FLOOR * LABELS_WITHIN_FLOOR)
      await made(page, { ...TRAILED, name: `the first-draw call ${size.height} ${theme}` })
      const strategy = await firstAndSettled(page, () => watched(page, `the first-draw call ${size.height} ${theme}`))
      expect(strategy.settled, "opening a strategy's day").toEqual(strategy.first)
      const later = await firstAndSettled(page, () => seekTo(page, since('11:00:00')))
      expect(later.settled, "a seek on a strategy's day").toEqual(later.first)
    })
  }
}
