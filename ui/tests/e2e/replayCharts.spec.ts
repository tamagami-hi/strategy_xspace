import { type Locator, type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, fromTheMenu, signedInAsAdmin } from './support'

const VIEWPORT = { width: 1280, height: 800 }
const DAY = '2026-10-26'
const STRATEGY = 'the four-chart straddle'
const STRIKE = '25,050'
const OTHER_STRIKE = '24,900'
const PLAYED_WITHIN_MS = 60_000
const BEFORE_THE_CE_EXIT = ((11 - 9) * 60 + 42 - 15) * 60 + 10
const TWO_HOURS_IN = 2 * 60 * 60
const SETTLED_WITHIN_MS = 10_000
const READ_EVERY_MS = 100
const FIVE_MINUTES_IN = 5 * 60
const PAST_THE_QUARTER = 31 * 60
const THREE_PM = 15 * 60
const MINUTE_MS = 60_000
const TIME_AXIS = 'tr:last-child > td:nth-child(2)'
const PRICE_AXIS = 'tr:first-child > td:nth-child(3)'
const CLOCK_LABEL = /^(\d{2}):(\d{2})(?::\d{2})?$/

interface Painted {
  at: number
  texts: string[]
}

declare global {
  interface Window {
    __painted: WeakMap<HTMLCanvasElement, Painted>
  }
}

function chart(page: Page, at: number) {
  return page.getByRole('region', { name: `Chart ${at}`, exact: true })
}

function drawn(page: Page, at: number, name: string) {
  return chart(page, at).getByRole('img', { name, exact: true })
}

function seriesRead(page: Page) {
  const seen: string[] = []
  page.on('request', (request) => {
    const url = new URL(request.url())
    if (url.pathname.endsWith('/series')) {
      seen.push(url.search)
    }
  })
  return seen
}

function alphaOf(colour: string) {
  const found = /\/\s*([\d.]+)\)$/.exec(colour) ?? /^rgba\([^,]+,[^,]+,[^,]+,\s*([\d.]+)\)$/.exec(colour)
  return found ? Number(found[1]) : 1
}

async function measuredFill(page: Page) {
  const area = await drawn(page, 1, 'NIFTY spot').boundingBox()
  if (area === null) {
    throw new Error('chart 1 is not on the page')
  }
  await page.keyboard.down('Shift')
  await page.mouse.move(area.x + area.width * 0.3, area.y + area.height * 0.3)
  await page.mouse.down()
  await page.mouse.move(area.x + area.width * 0.6, area.y + area.height * 0.6, { steps: 5 })
  await page.mouse.up()
  await page.keyboard.up('Shift')
  const label = chart(page, 1).getByRole('status', { name: 'Measured' })
  await expect(label).toBeVisible()
  const fill = await label.evaluate((node) => getComputedStyle(node.previousElementSibling as Element).backgroundColor)
  await page.keyboard.press('Escape')
  return alphaOf(fill)
}

async function seekTo(page: Page, seconds: number) {
  const slider = page.getByRole('slider', { name: 'Seek' })
  const first = Number(await slider.getAttribute('min'))
  await slider.fill(String(first + seconds * 1000))
  await slider.press('Shift')
}

function drawingOf(found: Locator) {
  return found.locator('canvas').evaluateAll((all) => all.map((each) => (each as HTMLCanvasElement).toDataURL()).join(' '))
}

async function settled(found: Locator) {
  let last = await drawingOf(found)
  await expect
    .poll(
      async () => {
        const next = await drawingOf(found)
        const same = next === last
        last = next
        return same
      },
      { message: 'the chart stops changing', timeout: SETTLED_WITHIN_MS, intervals: [READ_EVERY_MS] },
    )
    .toBe(true)
  return last
}

async function pointInto(page: Page, found: Locator) {
  const area = await found.boundingBox()
  if (area === null) {
    throw new Error('the chart is not on the page')
  }
  await page.mouse.move(area.x + area.width / 2, area.y + area.height / 2)
}

async function changedFrom(found: Locator, alone: string, message: string) {
  await expect.poll(async () => (await drawingOf(found)) === alone, { message, timeout: SETTLED_WITHIN_MS }).toBe(false)
}

function watchPaintedTexts(page: Page) {
  return page.addInitScript(() => {
    const painted = new WeakMap<HTMLCanvasElement, Painted>()
    Object.defineProperty(window, '__painted', { value: painted })
    const fill = CanvasRenderingContext2D.prototype.fillText
    CanvasRenderingContext2D.prototype.fillText = function (text: string, x: number, y: number, most?: number) {
      const at = Number(document.timeline.currentTime)
      const before = painted.get(this.canvas)
      painted.set(this.canvas, { at, texts: before?.at === at ? [...before.texts, text] : [text] })
      fill.call(this, text, x, y, most)
    }
  })
}

function paintedOn(page: Page, at: number, cell: string) {
  return chart(page, at)
    .locator(`.tv-lightweight-charts table ${cell} canvas`)
    .evaluateAll((all) => all.flatMap((each) => window.__painted.get(each as HTMLCanvasElement)?.texts ?? []).toSorted())
}

async function latestTimeLabel(page: Page, at: number) {
  const minutes = (await paintedOn(page, at, TIME_AXIS)).flatMap((label) => {
    const found = CLOCK_LABEL.exec(label)
    return found ? [Number(found[1]) * 60 + Number(found[2])] : []
  })
  return Math.max(-1, ...minutes)
}

async function settledPrices(page: Page, at: number) {
  let last = await paintedOn(page, at, PRICE_AXIS)
  await expect
    .poll(
      async () => {
        const next = await paintedOn(page, at, PRICE_AXIS)
        const same = next.join(' ') === last.join(' ')
        last = next
        return same && next.length > 0
      },
      { message: 'the price axis stops changing', timeout: SETTLED_WITHIN_MS, intervals: [READ_EVERY_MS] },
    )
    .toBe(true)
  return last
}

async function dragThePriceAxis(page: Page, at: number) {
  const axis = await chart(page, at).locator(`.tv-lightweight-charts table ${PRICE_AXIS}`).boundingBox()
  if (axis === null) {
    throw new Error('the price axis is not on the page')
  }
  await page.mouse.move(axis.x + axis.width / 2, axis.y + axis.height * 0.4)
  await page.mouse.down()
  await page.mouse.move(axis.x + axis.width / 2, axis.y + axis.height * 0.7, { steps: 8 })
  await page.mouse.up()
  await page.mouse.move(0, 0)
}

async function watchedWith(page: Page, strategy: string) {
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(strategy)
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${strategy}, version 1` })).toBeVisible()
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('combobox', { name: 'Strategy', exact: true }).selectOption({ label: `${strategy} (NIFTY)` })
  await page.getByRole('button', { name: 'Watch the day' }).click()
  await expect(page.getByText(`Watching ${DAY}, NIFTY, with ${strategy}, version 1, excl. brokerage`)).toBeVisible()
  await expect(page.getByRole('form', { name: 'Open a day' })).toBeHidden()
}

test('a day is watched in four charts, its positions open and then closed, and an event of it is gone to', async ({ page }) => {
  test.setTimeout(150_000)
  await page.setViewportSize(VIEWPORT)
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(String(error)))
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  const reads = seriesRead(page)
  await watchedWith(page, STRATEGY)
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toHaveText('09:15:00')
  await expect(drawn(page, 1, 'NIFTY spot')).toBeVisible()
  await expect(page.getByText('No position yet')).toBeVisible()
  const below = await page.getByRole('region', { name: 'Controls' }).evaluate((node) => {
    const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
    return (window.innerHeight - node.getBoundingClientRect().bottom) / rem
  })
  expect(below, 'the charts take the window down to the page padding').toBeLessThanOrEqual(3)

  await page.getByRole('group', { name: 'Charts shown' }).getByRole('button', { name: 'Four charts' }).click()
  await expect(page.getByRole('region', { name: /^Chart \d$/ })).toHaveCount(4)
  await expect(drawn(page, 2, 'NIFTY ATM straddle')).toBeVisible()
  await chart(page, 3).getByRole('combobox', { name: 'Chart of' }).selectOption({ label: 'Straddle at a strike' })
  await chart(page, 3).getByRole('combobox', { name: 'Strike' }).selectOption({ label: STRIKE })
  await expect(drawn(page, 3, `NIFTY ${STRIKE} straddle`)).toBeVisible()
  await chart(page, 4).getByRole('combobox', { name: 'Chart of' }).selectOption({ label: 'CE at a strike' })
  await chart(page, 4).getByRole('combobox', { name: 'Strike' }).selectOption({ label: OTHER_STRIKE })
  await expect(drawn(page, 4, `NIFTY ${OTHER_STRIKE} CE`)).toBeVisible()
  await expect(page.getByText('Reading the day…')).toHaveCount(0)

  await page.getByRole('group', { name: 'Speed' }).getByRole('button', { name: '60x', exact: true }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  const open = page.getByRole('list', { name: 'Open positions' })
  const closed = page.getByRole('list', { name: 'Closed positions' })
  await expect(open.getByRole('listitem')).toHaveCount(2, { timeout: PLAYED_WITHIN_MS })
  await expect(open.getByRole('listitem').filter({ hasText: 'NIFTY 25,000 CE' })).toContainText(/Leg 1: ₹[\d.]+, now ₹[\d.]+/)
  await expect(closed).toHaveCount(0)
  await seekTo(page, BEFORE_THE_CE_EXIT)
  await expect(closed.getByRole('listitem')).toHaveCount(1, { timeout: PLAYED_WITHIN_MS })
  await expect(open.getByRole('listitem')).toHaveCount(1)
  await expect(page.getByRole('button', { name: 'Pause' })).toBeVisible()
  const left = closed.getByRole('listitem').filter({ hasText: 'NIFTY 25,000 CE' })
  await expect(left).toContainText(/Leg 1: ₹[\d.]+ at 09:20:01, out at ₹[\d.]+ at 11:42:18, stop loss/)
  await expect(left.locator('[data-tone="loss"]').last()).toContainText('-₹')
  await page.getByRole('slider', { name: 'Seek' }).press('End')
  await expect(page.getByRole('status', { name: 'End of the day' })).toBeVisible({ timeout: PLAYED_WITHIN_MS })
  await expect(closed.getByRole('listitem')).toHaveCount(2)
  await expect(open).toHaveCount(0)
  for (const at of [1, 2, 3, 4]) {
    await expect(chart(page, at).locator('[data-last]'), `chart ${at} is drawn`).toHaveAttribute('data-last', /^\d+$/)
  }
  for (const colorScheme of ['dark', 'light'] as const) {
    await page.emulateMedia({ colorScheme })
    expect(await measuredFill(page), `the measure box shows the candles in ${colorScheme}`).toBeLessThan(0.5)
  }

  const events = page.getByRole('list', { name: 'Events' })
  await events.getByRole('button', { name: /^11:42:18, Bought back 65 NIFTY 25,000 CE at ₹/ }).click()
  await expect(clock).toHaveText('11:42:18')
  await expect(page.getByRole('status', { name: 'End of the day' })).toHaveCount(0)
  await expect(closed.getByRole('listitem')).toHaveCount(1)
  await expect(open.getByRole('listitem')).toHaveCount(1)
  await expect(events.getByRole('button', { name: /Bought back 65 NIFTY 25,000 PE/ })).toHaveCount(0)
  await page.keyboard.press('ArrowLeft')
  await expect(clock).toHaveText('11:42:17')
  await expect(open.getByRole('listitem')).toHaveCount(2)

  await open.getByRole('button', { name: /NIFTY 25,000 PE/ }).click()
  await expect(drawn(page, 4, 'NIFTY 25,000 PE')).toBeVisible()
  await expect(drawn(page, 3, `NIFTY ${STRIKE} straddle`)).toBeVisible()
  expect([...new Set(reads)], 'each chart is read once').toEqual(reads)
  await expect(page.getByRole('alert')).toHaveCount(0)
  expect(errors).toEqual([])
})

test('only the chart under the pointer draws a crosshair, and the chart the pointer left keeps no line', async ({ page }) => {
  test.setTimeout(90_000)
  await page.setViewportSize(VIEWPORT)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toHaveText('09:15:00')
  await page.getByRole('group', { name: 'Charts shown' }).getByRole('button', { name: 'Two charts side by side' }).click()
  await expect(page.getByRole('region', { name: /^Chart \d$/ })).toHaveCount(2)
  await seekTo(page, TWO_HOURS_IN)
  await expect(clock).toHaveText('11:15:00')
  await expect(page.getByText('Paused')).toBeVisible()
  await expect(page.getByText('Reading the day…')).toHaveCount(0)
  const first = drawn(page, 1, 'NIFTY spot')
  const second = drawn(page, 2, 'NIFTY ATM straddle')
  for (const at of [1, 2]) {
    await expect(chart(page, at).locator('[data-last]'), `chart ${at} is drawn`).toHaveAttribute('data-last', /^\d+$/)
  }
  const firstAlone = await settled(first)
  const secondAlone = await settled(second)

  await pointInto(page, first)
  await changedFrom(first, firstAlone, 'chart 1 draws its own crosshair under the pointer')
  expect((await settled(second)) === secondAlone, 'chart 2 draws no crosshair while chart 1 is pointed at').toBe(true)

  await pointInto(page, second)
  await changedFrom(second, secondAlone, 'chart 2 draws its own crosshair under the pointer')
  expect((await settled(first)) === firstAlone, 'chart 1 keeps no line once the pointer moves to chart 2').toBe(true)
})

test("Fit frames the whole day and the prices drawn while the replay is early, drawing each bar into it, until a drag or Latest", async ({ page }) => {
  test.setTimeout(90_000)
  await page.setViewportSize(VIEWPORT)
  await watchPaintedTexts(page)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.goto(`/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toHaveText('09:15:00')
  await page.mouse.move(0, 0)
  await seekTo(page, FIVE_MINUTES_IN)
  await expect(clock).toHaveText('09:20:00')
  await expect(page.getByText('Paused')).toBeVisible()
  await expect(page.getByText('Reading the day…')).toHaveCount(0)
  const last = chart(page, 1).locator('[data-last]')
  await expect(last).toHaveAttribute('data-last', /^\d+$/)
  const fit = chart(page, 1).getByRole('button', { name: 'Fit' })
  await fit.click()
  await expect(fit).toHaveAttribute('aria-pressed', 'true')
  await expect
    .poll(() => latestTimeLabel(page, 1), { message: 'at 09:20 the time axis is labelled to 15:00 or later', timeout: SETTLED_WITHIN_MS })
    .toBeGreaterThanOrEqual(THREE_PM)

  const slider = page.getByRole('slider', { name: 'Seek' })
  for (const [move, shown] of [
    [() => page.keyboard.press('Shift+ArrowRight'), '09:21:00'],
    [() => seekTo(page, PAST_THE_QUARTER), '09:46:00'],
  ] as const) {
    const before = (await last.getAttribute('data-last')) ?? ''
    await move()
    await expect(clock).toHaveText(shown)
    await expect(last, `a bar is drawn into the frame by ${shown}`).not.toHaveAttribute('data-last', before)
    const now = Number(await slider.inputValue())
    expect(Number(await last.getAttribute('data-last')) + MINUTE_MS, "no bar is drawn past the replay's second").toBeLessThanOrEqual(now)
    await expect(fit).toHaveAttribute('aria-pressed', 'true')
    await expect.poll(() => latestTimeLabel(page, 1), { message: `the frame still reaches 15:00 at ${shown}` }).toBeGreaterThanOrEqual(THREE_PM)
  }

  const fitted = await settledPrices(page, 1)
  await dragThePriceAxis(page, 1)
  await expect(fit, 'a drag of the price axis turns Fit off').toHaveAttribute('aria-pressed', 'false')
  await expect.poll(() => paintedOn(page, 1, PRICE_AXIS), { message: 'the drag moved the price axis' }).not.toEqual(fitted)
  await fit.click()
  await expect(fit).toHaveAttribute('aria-pressed', 'true')
  await expect.poll(() => paintedOn(page, 1, PRICE_AXIS), { message: 'Fit fits the prices drawn again', timeout: SETTLED_WITHIN_MS }).toEqual(fitted)

  await chart(page, 1).getByRole('button', { name: 'Latest' }).click()
  await expect(fit).toHaveAttribute('aria-pressed', 'false')
  await expect
    .poll(() => latestTimeLabel(page, 1), { message: "Latest goes to the replay's second, not to the day's end", timeout: SETTLED_WITHIN_MS })
    .toBeLessThan(THREE_PM)
})
