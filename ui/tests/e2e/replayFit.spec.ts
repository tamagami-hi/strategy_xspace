import { expect, test } from '@playwright/test'
import {
  DAY,
  PRICE_AXIS,
  SETTLED_WITHIN_MS,
  THREE_PM,
  VIEWPORT,
  chart,
  dragThePriceAxis,
  fitted,
  framedToThree,
  latestTimeLabel,
  paintedOn,
  seekTo,
  settledPrices,
  showing,
  watchPaintedTexts,
} from './replayFrame'
import { closeTheSessionToday, signedInAsAdmin } from './support'

const NARROWER = { width: 1024, height: 700 }
const FIVE_MINUTES_IN = 5 * 60
const PAST_THE_QUARTER = 31 * 60
const MINUTE_MS = 60_000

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
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeVisible()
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

test('Fit keeps the whole day framed at five minutes, through a change of layout from one chart to two and four, and a narrower window', async ({ page }) => {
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
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeVisible()
  await expect(page.getByText('Reading the day…')).toHaveCount(0)
  await fitted(page, 1)
  await framedToThree(page, 1, 'at one minute')
  await chart(page, 1).getByRole('group', { name: 'Timeframe' }).getByRole('button', { name: '5m', exact: true }).click()
  await expect(chart(page, 1).getByRole('group', { name: 'Timeframe' }).getByRole('button', { name: '5m', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await framedToThree(page, 1, 'at five minutes')

  await showing(page, 'Two charts side by side', 2)
  await framedToThree(page, 1, 'once it shares the width with chart 2')
  await fitted(page, 2)
  await framedToThree(page, 2, 'beside chart 1')
  await showing(page, 'Four charts', 4)
  await fitted(page, 3)
  await fitted(page, 4)
  for (const at of [1, 2, 3, 4]) {
    await framedToThree(page, at, 'in four charts')
  }
  await page.setViewportSize(NARROWER)
  for (const at of [1, 2, 3, 4]) {
    await framedToThree(page, at, 'in a narrower window')
  }
  await expect(clock).toHaveText('09:20:00')
})
