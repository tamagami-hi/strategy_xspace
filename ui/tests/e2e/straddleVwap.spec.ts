import { type APIRequestContext, type Page, expect, test } from '@playwright/test'
import { type ReplaySeriesReply, daySeries } from '../../src/replay/charts/daySeries'
import { priceText } from '../../src/replay/charts/paneChart'
import { FIXTURE_HOOK_MS, FIXTURE_ORIGIN, loaded, read, signedIn, startFixtureApp, stopFixtureApp } from './fixtureApp'
import { HIGH, LOW, MINUTES_DAY, writeMinutesArchive } from './minutesDay'
import { type Legs, keyOf, legOf, minutesOf, spikesStamps, stampAt } from './minuteStamps'
import { menuClosed } from './replayFrame'
import { csrfOf, patiently } from './support'

const VIEWPORT = { width: 1280, height: 800 }
const LAST_SECOND = '09:19:05'
const ENDED_WITHIN_MS = 60_000
const HUNDRED = 100
const SIDES = ['ce', 'pe'] as const

let fixture: Awaited<ReturnType<typeof startFixtureApp>> | undefined

test.beforeAll(async () => {
  test.setTimeout(FIXTURE_HOOK_MS)
  fixture = await startFixtureApp({ env: { SSP_ARCHIVE_DIR: writeMinutesArchive() } })
})

test.afterAll(async () => {
  await stopFixtureApp(fixture)
})

async function opened(page: Page) {
  await signedIn(page)
  const made = await patiently(async () => page.request.post('/api/v1/replays', { data: { date: MINUTES_DAY, underlying: 'NIFTY' }, headers: { 'X-SSP-CSRF': await csrfOf(page) } }))
  expect(made.status(), await made.text()).toBe(201)
  return ((await made.json()) as { replay_id: string }).replay_id
}

async function legsOf(request: APIRequestContext, id: string): Promise<Legs> {
  const legs: Legs = new Map()
  for (const strike of [LOW, HIGH]) {
    for (const side of SIDES) {
      legs.set(keyOf(strike, side), await legOf(request, id, MINUTES_DAY, side, strike))
    }
  }
  return legs
}

function straddleMinutes(legs: Legs, strike: number) {
  const puts = legs.get(keyOf(strike, 'pe')) ?? []
  const readings = (legs.get(keyOf(strike, 'ce')) ?? []).map(({ ts, ltp }) => {
    const put = puts.find((each) => each.ts === ts)?.ltp ?? null
    return { ts, strike, price: ltp === null || put === null ? null : ltp + put }
  })
  return minutesOf(readings)
}

function expectServed(served: ReplaySeriesReply, stamps: ReturnType<typeof spikesStamps>, what: string) {
  const series = daySeries(served)
  series.ts.forEach((ts, at) => {
    const paise = stampAt(stamps, ts)
    const expected = paise === null ? null : paise / HUNDRED
    const found = series.value[at]
    if (found === null || expected === null) {
      expect(found, `${what} at ${ts}`).toBe(expected)
    } else {
      expect(found, `${what} at ${ts}`).toBeCloseTo(expected, 6)
    }
  })
  return series.value.filter((value) => value !== null).length
}

test("the server's straddle VWAPs are Spike's minute VWAP of the day's legs, at a strike and following the ATM strike, whatever the width", async ({ browser }) => {
  test.setTimeout(120_000)
  const context = await browser.newContext({ baseURL: FIXTURE_ORIGIN })
  const page = await context.newPage()
  const id = await opened(page)
  const legs = await legsOf(page.request, id)
  let known = 0
  for (const strike of [LOW, HIGH]) {
    const stamps = spikesStamps(straddleMinutes(legs, strike), legs, SIDES)
    const plain = await read<ReplaySeriesReply>(page.request, `/api/v1/replays/${id}/series?of=straddle_vwap&strike_paise=${strike}`)
    known += expectServed(plain, stamps, `the straddle at ${strike}`)
    for (const width of [1, 60, 900]) {
      const cached = await read<ReplaySeriesReply>(page.request, `/api/v1/replays/${id}/series?of=straddle_vwap&strike_paise=${strike}&width_seconds=${width}`)
      expect(cached, `an older dashboard's width ${width} is answered the same`).toEqual(plain)
    }
  }
  const atm = daySeries(await read<ReplaySeriesReply>(page.request, `/api/v1/replays/${id}/series?of=atm_straddle`))
  const atmReadings = atm.ts.map((ts, at) => {
    const rupees = atm.value[at]
    return { ts, strike: atm.strike?.[at] ?? null, price: rupees === null ? null : Math.round(rupees * HUNDRED) }
  })
  expect(new Set(atm.strike).size, 'the ATM strike moves on the written day').toBeGreaterThan(1)
  const atmVwap = await read<ReplaySeriesReply>(page.request, `/api/v1/replays/${id}/series?of=atm_straddle_vwap`)
  known += expectServed(atmVwap, spikesStamps(minutesOf(atmReadings), legs, SIDES), 'the ATM straddle')
  expect(known, 'known values are compared, not only unknown ones').toBeGreaterThan(4)
  await context.close()
})

test("a CE chart's VWAP is Spike's minute VWAP of its own price and volume, the same at every timeframe", async ({ browser }) => {
  test.setTimeout(120_000)
  const context = await browser.newContext({ baseURL: FIXTURE_ORIGIN, viewport: VIEWPORT })
  const page = await context.newPage()
  const id = await opened(page)
  const legs = await legsOf(page.request, id)
  const call = legs.get(keyOf(LOW, 'ce')) ?? []
  const stamps = spikesStamps(minutesOf(call.map(({ ts, ltp }) => ({ ts, strike: LOW, price: ltp }))), new Map([[keyOf(LOW, 'ce'), call]]), ['ce'])
  await loaded(page, `/replay?date=${MINUTES_DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const chart = page.getByRole('region', { name: 'Chart 1', exact: true })
  await chart.getByRole('combobox', { name: 'Chart of' }).selectOption({ label: 'CE at a strike' })
  await chart.getByRole('combobox', { name: 'Strike' }).selectOption(String(LOW))
  await chart.getByRole('button', { name: /^Indicators/ }).click()
  await chart.getByRole('checkbox', { name: 'VWAP' }).check()
  await menuClosed(page)
  const slider = page.getByRole('slider', { name: 'Seek' })
  await slider.fill(await slider.getAttribute('max') ?? '')
  await slider.press('Shift')
  await expect(page.getByRole('timer', { name: 'Replay clock' })).toHaveText(LAST_SECOND)
  const end = (call.at(-1)?.ts ?? 0)
  const expected = `VWAP ${priceText((stampAt(stamps, end) ?? 0) / HUNDRED)}`
  for (const width of ['1m', '5m', '1s']) {
    await chart.getByRole('group', { name: 'Timeframe' }).getByRole('button', { name: width, exact: true }).click()
    await expect(chart.locator('[data-vwap]'), `at ${width}`).toHaveText(expected)
  }
  await context.close()
})

interface LegendWatch {
  heights: number[]
  texts: string[]
  watching: boolean
}

declare global {
  interface Window {
    __legend: LegendWatch
  }
}

const LEGEND = 'section[aria-label="Chart 1"] p:has(> strong)'

function watchLegend(page: Page) {
  return page.evaluate((selector) => {
    const watch: LegendWatch = { heights: [], texts: [], watching: true }
    window.__legend = watch
    const look = () => {
      if (!watch.watching) {
        return
      }
      const legend = document.querySelector(selector)
      const height = legend?.getBoundingClientRect().height
      const shown = legend?.querySelector('[data-vwap]')?.textContent ?? ''
      if (height !== undefined && watch.heights.at(-1) !== height) {
        watch.heights.push(height)
      }
      if (watch.texts.at(-1) !== shown) {
        watch.texts.push(shown)
      }
      requestAnimationFrame(look)
    }
    look()
  }, LEGEND)
}

test("with VWAP chosen a straddle chart's legend reads its value, and the legend keeps its height while the day plays", async ({ browser }) => {
  test.setTimeout(120_000)
  const context = await browser.newContext({ baseURL: FIXTURE_ORIGIN, viewport: VIEWPORT })
  const page = await context.newPage()
  await signedIn(page)
  await loaded(page, `/replay?date=${MINUTES_DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toHaveText('09:15:00')
  await page.getByRole('group', { name: 'Charts shown' }).getByRole('button', { name: 'Four charts' }).click()
  await expect(page.getByRole('region', { name: /^Chart \d$/ })).toHaveCount(4)
  const chart = page.getByRole('region', { name: 'Chart 1', exact: true })
  await chart.getByRole('combobox', { name: 'Chart of' }).selectOption({ label: 'Straddle at a strike' })
  await chart.getByRole('combobox', { name: 'Strike' }).selectOption(String(HIGH))
  await chart.getByRole('combobox', { name: 'Timeframe' }).selectOption({ label: '1s' })
  await chart.getByRole('button', { name: /^Indicators/ }).click()
  await chart.getByRole('checkbox', { name: 'VWAP' }).check()
  await menuClosed(page)
  const shown = chart.locator('[data-vwap]')
  await expect(shown).toHaveText('VWAP unknown')
  await watchLegend(page)
  await page.getByRole('group', { name: 'Speed' }).getByRole('button', { name: '10x', exact: true }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(clock).toHaveText(LAST_SECOND, { timeout: ENDED_WITHIN_MS })
  await expect(shown).toHaveText(`VWAP ${priceText((18_600 * 100 + 19_000 * 300 + 19_200 * 100) / 500 / HUNDRED)}`)
  const watched = await page.evaluate(() => {
    window.__legend.watching = false
    return window.__legend
  })
  expect(watched.texts.filter((text) => /^VWAP \d/.test(text)).length, `the value changed as the day played: ${watched.texts.join(' | ')}`).toBeGreaterThan(2)
  expect(watched.heights, "the legend's box keeps its height while VWAP appears and changes").toHaveLength(1)
  await context.close()
})
