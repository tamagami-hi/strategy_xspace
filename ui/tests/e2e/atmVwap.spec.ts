import { type Locator, type Page, expect, test } from '@playwright/test'
import { strikeText } from '../../src/format/strike'
import { type DaySeries, type ReplaySeriesReply, daySeries, reachedBy } from '../../src/replay/charts/daySeries'
import { FIXTURE_HOOK_MS, FIXTURE_ORIGIN, loaded, read, signedIn, startFixtureApp, stopFixtureApp } from './fixtureApp'

const DAY = '2026-09-01'
const VIEWPORT = { width: 1280, height: 800 }
const PRICE = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
const SWEEP_STEPS = 160
const EDGE = 2
const OPEN = '09:15:'
const SECOND_MS = 1000

declare global {
  interface Window {
    __vwapTexts: Set<string>
  }
}

let fixture: Awaited<ReturnType<typeof startFixtureApp>> | undefined

test.beforeAll(async () => {
  test.setTimeout(FIXTURE_HOOK_MS)
  fixture = await startFixtureApp()
})

test.afterAll(async () => {
  await stopFixtureApp(fixture)
})

function watchVwapTexts(page: Page) {
  return page.evaluate(() => {
    const texts = new Set<string>()
    window.__vwapTexts = texts
    const pane = document.querySelector('section[aria-label="Chart 1"]')
    const note = () => {
      const shown = pane?.querySelector('[data-vwap]')?.textContent
      if (shown) {
        texts.add(shown)
      }
    }
    note()
    new MutationObserver(note).observe(pane as Node, { subtree: true, childList: true, characterData: true })
  })
}

async function seenWhileSwept(page: Page, canvas: Locator) {
  await page.evaluate(() => window.__vwapTexts.clear())
  const box = await canvas.boundingBox()
  if (box === null) {
    throw new Error('the chart is not on the page')
  }
  for (let step = 0; step <= SWEEP_STEPS; step += 1) {
    await page.mouse.move(box.x + EDGE + ((box.width - 2 * EDGE) * step) / SWEEP_STEPS, box.y + box.height / 2)
  }
  await page.mouse.move(0, 0)
  return page.evaluate(() => [...window.__vwapTexts].sort())
}

async function seekTo(page: Page, seconds: number) {
  const slider = page.getByRole('slider', { name: 'Seek' })
  const first = Number(await slider.getAttribute('min'))
  await slider.fill(String(first + seconds * SECOND_MS))
  await slider.press('Shift')
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText(`${OPEN}${String(seconds).padStart(2, '0')}`)
}

function expectedTexts(atm: DaySeries, served: DaySeries, clock: number, strike: number) {
  const reached = atm.ts.slice(0, reachedBy(atm.ts, clock))
  const candles = reached.filter((_, at) => atm.value[at] !== null)
  const texts = candles.map((ts) => {
    const value = served.value[reachedBy(served.ts, ts) - 1]
    const shown = value === null || value === undefined ? 'unknown' : PRICE.format(value)
    return `VWAP ${shown} at ${strikeText(strike)} now`
  })
  return [...new Set(texts)].sort()
}

test("the ATM straddle chart draws the straddle VWAP of the strike ATM at the clock, whole, and the new strike's after a seek", async ({ browser }) => {
  test.setTimeout(120_000)
  const context = await browser.newContext({ baseURL: FIXTURE_ORIGIN, viewport: VIEWPORT })
  const page = await context.newPage()
  await signedIn(page)
  await loaded(page, `/replay?date=${DAY}&underlying=NIFTY`)
  const opening = page.waitForResponse((reply) => reply.request().method() === 'POST' && new URL(reply.url()).pathname === '/api/v1/replays')
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const { replay_id: id } = (await (await opening).json()) as { replay_id: string }
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText(`${OPEN}00`)
  const chart = page.getByRole('region', { name: 'Chart 1', exact: true })
  await chart.getByRole('combobox', { name: 'Chart of' }).selectOption({ label: 'ATM straddle' })
  await chart.getByRole('group', { name: 'Timeframe' }).getByRole('button', { name: '1s' }).click()
  await chart.getByRole('button', { name: /^Indicators/ }).click()
  await chart.getByRole('checkbox', { name: 'VWAP' }).check()
  await page.keyboard.press('Escape')
  await chart.getByRole('button', { name: 'Fit' }).click()
  const canvas = chart.getByRole('img', { name: 'NIFTY ATM straddle' })
  const atm = daySeries(await read<ReplaySeriesReply>(page.request, `/api/v1/replays/${id}/series?of=atm_straddle`))
  const strikeAt = (clock: number) => atm.strike?.[reachedBy(atm.ts, clock) - 1] ?? null
  const first = atm.ts[0] ?? 0
  await watchVwapTexts(page)
  const strikes: number[] = []
  for (const seconds of [12, 16]) {
    await seekTo(page, seconds)
    const clock = first + seconds * SECOND_MS
    const strike = strikeAt(clock)
    if (strike === null) {
      throw new Error(`no ATM strike at ${seconds}`)
    }
    strikes.push(strike)
    const served = daySeries(await read<ReplaySeriesReply>(page.request, `/api/v1/replays/${id}/series?of=straddle_vwap&strike_paise=${strike}&width_seconds=1`))
    const expected = expectedTexts(atm, served, clock, strike)
    await expect(chart.locator('[data-vwap]')).toHaveText(new RegExp(`at ${strikeText(strike)} now$`))
    expect(await seenWhileSwept(page, canvas), `every VWAP point at 09:15:${seconds}, the strike ${strikeText(strike)}'s`).toEqual(expected)
    expect(expected.some((text) => /VWAP \d/.test(text)), 'known values are compared').toBe(true)
  }
  expect(strikes[0], 'the ATM strike moves between the two clocks').not.toBe(strikes[1])
  await seekTo(page, 3)
  await expect(chart.locator('[data-vwap]')).toHaveText('VWAP unknown: no ATM strike now')
  await context.close()
})
