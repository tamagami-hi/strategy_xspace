import { type ChildProcess, execFileSync, spawn } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { mkdirSync, rmSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type APIRequestContext, type Browser, type BrowserContext, type Page, expect, test } from '@playwright/test'
import { type VolumeSeries, createVolumeTally, marketVolumes } from '../../src/replay/charts/barVolume'
import { type Candle, type Drawn, NOTHING_DRAWN, advance, originOf } from '../../src/replay/charts/candles'
import { type DaySeries, type ReplaySeriesReply, dayReach, daySeries } from '../../src/replay/charts/daySeries'
import { barsOf, closesOf, createIndicatorBook } from '../../src/replay/charts/indicatorLines'
import { ADMIN, csrfOf } from './support'

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const port = Number(process.env.SSP_E2E_PORT ?? 31450) + 5
const ORIGIN = `http://127.0.0.1:${port}`
const ARCHIVE = `${repository}tests/fixtures/archive`
const DAY = '2026-09-01'
const LAST_FRAME_DAY = '2026-10-29'
const WIDTHS = [1, 5, 60]
const FALLS = 2_465_000
const STARTED_WITHIN_MS = 60_000
const ENDED_WITHIN_MS = 60_000
const STOPPED_WITHIN_MS = 5_000
const LAST_SECOND = '09:15:17'
const VIEWPORT = { width: 1280, height: 800 }
const SECOND_MS = 1000
const TOO_MANY = 429
const REGISTERED = "select count(*) from jobs where kind = 'registry_check' and status = 'done'"

interface Leg {
  price: DaySeries
  volume: VolumeSeries
}

interface Opened {
  replay_id: string
  grid: { first_ts: number; last_ts: number }
  chain: { strikes: number[] }
}

interface Day {
  context: BrowserContext
  request: APIRequestContext
  date: string
  opened: Opened
}

interface Compared {
  known: number
  atTheMoney: ReadonlySet<number>
  last: Map<string, number | null>
}

const name = `ssp_test_${randomBytes(16).toString('hex')}`
const data = `${repository}target/e2e-data/${name}`
const testDatabase = process.env.SSP_TEST_DATABASE_URL ?? ''
const database = `${testDatabase.slice(0, testDatabase.lastIndexOf('/'))}/${name}`
let app: ChildProcess | undefined

function registered() {
  if (app?.exitCode !== null && app?.exitCode !== undefined) {
    throw new Error(`the app on the fixture archive exited ${app.exitCode}`)
  }
  try {
    return execFileSync('psql', [database, '-Atc', REGISTERED], { stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim() !== '0'
  } catch {
    return false
  }
}

async function portFree() {
  try {
    await fetch(`${ORIGIN}/health`)
    return false
  } catch {
    return true
  }
}

async function waitOut(retryAfter: string | undefined) {
  await new Promise((done) => setTimeout(done, Number(retryAfter ?? 1) * SECOND_MS))
}

async function loaded(page: Page, path: string): Promise<void> {
  const reply = await page.goto(path)
  if (reply?.status() === TOO_MANY) {
    await waitOut(reply.headers()['retry-after'])
    return loaded(page, path)
  }
  expect(reply?.ok(), `${path} answered ${reply?.status()}`).toBe(true)
}

async function signedIn(page: Page): Promise<void> {
  const login = await page.request.post('/api/v1/auth/login', { data: ADMIN })
  if (login.status() === TOO_MANY) {
    await waitOut(login.headers()['retry-after'])
    return signedIn(page)
  }
  expect(login.ok(), await login.text()).toBe(true)
  await loaded(page, '/')
  await expect(page.getByRole('button', { name: `Account: ${ADMIN.username}` })).toBeVisible()
}

test.beforeAll(async () => {
  expect(await portFree(), `nothing else serves on ${ORIGIN}: the other specs use SSP_E2E_PORT + 0, 1 and 2`).toBe(true)
  execFileSync('psql', [testDatabase, '-qc', `create database ${name}`])
  mkdirSync(data, { recursive: true })
  app = spawn(`${repository}target/debug/ssp-app`, [], {
    stdio: 'ignore',
    env: {
      PATH: process.env.PATH,
      SSP_HTTP_ADDR: `127.0.0.1:${port}`,
      SSP_DATABASE_URL: database,
      SSP_APP_DATA_DIR: data,
      SSP_HOME: repository,
      SSP_ARCHIVE_DIR: ARCHIVE,
      SSP_REQUIRE_ACCESS: 'false',
      SSP_DEV_ACCESS_EMAIL: 'e2e@strategyspace.test',
      SSP_ADMIN_USERNAME: ADMIN.username,
      SSP_ADMIN_PASSWORD: ADMIN.password,
      SSP_LOG: 'warn',
    },
  })
  await expect.poll(registered, { timeout: STARTED_WITHIN_MS, message: 'the fixture archive is registered' }).toBe(true)
})

test.afterAll(async () => {
  if (app !== undefined && app.exitCode === null) {
    const exited = new Promise((done) => app?.once('exit', done))
    app.kill('SIGTERM')
    const killed = setTimeout(() => app?.kill('SIGKILL'), STOPPED_WITHIN_MS)
    await exited
    clearTimeout(killed)
  }
  execFileSync('psql', [testDatabase, '-qc', `drop database if exists ${name} with (force)`])
  rmSync(data, { recursive: true, force: true })
})

async function read<T>(request: APIRequestContext, path: string): Promise<T> {
  const reply = await request.get(path)
  if (reply.status() === TOO_MANY) {
    await new Promise((done) => setTimeout(done, Number(reply.headers()['retry-after'] ?? 1) * SECOND_MS))
    return read(request, path)
  }
  expect(reply.status(), path).toBe(200)
  return (await reply.json()) as T
}

async function legOf(request: APIRequestContext, day: Day, kind: 'ce' | 'pe', strike: number): Promise<Leg> {
  const price = daySeries(await read<ReplaySeriesReply>(request, `/api/v1/replays/${day.opened.replay_id}/series?of=${kind}&strike_paise=${strike}`))
  const { fromTs, toTs } = dayReach(day.opened.grid)
  const path = `/api/v1/market/series?security_id=${price.security}&date=${day.date}&fields=volume&from_ts=${fromTs}&to_ts=${toTs}`
  return { price, volume: marketVolumes(await read(request, path)) }
}

function grownBy(candles: readonly Candle[], changed: readonly Candle[]) {
  const first = changed.at(0)
  const kept = first !== undefined && candles.at(-1)?.start === first.start ? candles.slice(0, -1) : candles
  return [...kept, ...changed]
}

function chartVwaps({ price, volume }: Leg, origin: number, width: number, clocks: readonly number[]) {
  const tally = createVolumeTally()
  const book = createIndicatorBook()
  let drawn: Drawn = NOTHING_DRAWN
  let candles: Candle[] = []
  return clocks.map((clock) => {
    const grown = advance(price, width, origin, drawn, clock)
    candles = grownBy(candles, grown.changed)
    drawn = grown.drawn
    const bars = barsOf(candles, tally.read(volume, origin, width, clock), volume, origin, width)
    const { lines } = book.read(['vwap'], { closes: closesOf(candles, price, width, clock), bars, served: null })
    return lines[0]?.points.at(-1)?.value ?? null
  })
}

function added(call: readonly (number | null)[], put: readonly (number | null)[]) {
  return call.map((value, at) => (value === null || put[at] === null ? null : value + (put[at] ?? 0)))
}

function expectSame(served: readonly (number | null)[], worked: readonly (number | null)[], what: string) {
  expect(served, what).toHaveLength(worked.length)
  served.forEach((value, at) => {
    const expected = worked[at]
    if (value === null || expected === null) {
      expect(value, `${what}, frame ${at}`).toBe(expected)
    } else {
      expect(value, `${what}, frame ${at}`).toBeCloseTo(expected, 6)
    }
  })
}

async function dayOpened(browser: Browser, date: string): Promise<Day> {
  const context = await browser.newContext({ baseURL: ORIGIN })
  const page = await context.newPage()
  await signedIn(page)
  const made = await page.request.post('/api/v1/replays', { data: { date, underlying: 'NIFTY' }, headers: { 'X-SSP-CSRF': await csrfOf(page) } })
  expect(made.status(), await made.text()).toBe(201)
  return { context, request: page.request, date, opened: (await made.json()) as Opened }
}

async function compared(day: Day, extra: readonly number[]): Promise<Compared> {
  const { request, opened } = day
  const id = opened.replay_id
  const origin = originOf(opened.grid.first_ts)
  const atm = await read<ReplaySeriesReply>(request, `/api/v1/replays/${id}/series?of=atm_straddle`)
  const atmStrikes = atm.strike ?? []
  const atTheMoney = new Set(atmStrikes.flatMap((strike) => (strike === null ? [] : [strike])))
  const middle = opened.chain.strikes[Math.floor(opened.chain.strikes.length / 2)]
  const strikes = [...new Set([middle, ...extra, ...atTheMoney])]
  const legs = new Map<number, [Leg, Leg]>()
  for (const strike of strikes) {
    legs.set(strike, [await legOf(request, day, 'ce', strike), await legOf(request, day, 'pe', strike)])
  }
  const result: Compared = { known: 0, atTheMoney, last: new Map() }
  for (const width of WIDTHS) {
    const worked = new Map<number, (number | null)[]>()
    for (const strike of strikes) {
      const served = daySeries(await read(request, `/api/v1/replays/${id}/series?of=straddle_vwap&strike_paise=${strike}&width_seconds=${width}`))
      const [call, put] = legs.get(strike) ?? []
      if (call === undefined || put === undefined) {
        throw new Error(`no legs at ${strike}`)
      }
      const sum = added(chartVwaps(call, origin, width, served.ts), chartVwaps(put, origin, width, served.ts))
      expectSame(served.value, sum, `${day.date}, ${strike} at ${width} s`)
      result.known += sum.filter((value) => value !== null).length
      result.last.set(`${strike} ${width}`, served.value.at(-1) ?? null)
      worked.set(strike, sum)
    }
    const served = daySeries(await read(request, `/api/v1/replays/${id}/series?of=atm_straddle_vwap&width_seconds=${width}`))
    const sum = atmStrikes.map((strike, at) => (strike === null ? null : (worked.get(strike)?.[at] ?? null)))
    expectSame(served.value, sum, `${day.date}, the ATM straddle at ${width} s`)
  }
  return result
}

test("the server's straddle VWAP is the app's own CE VWAP plus its PE VWAP, at a strike and at the ATM strike", async ({ browser }) => {
  test.setTimeout(120_000)
  const day = await dayOpened(browser, DAY)
  const { known, atTheMoney } = await compared(day, [FALLS])
  expect(atTheMoney.size, 'the ATM strike moves on the fixture day').toBeGreaterThan(1)
  expect(known, 'the check compares known values, not only unknown ones').toBeGreaterThan(40)
  await day.context.close()
})

test("the server's straddle VWAP is the app's own CE VWAP plus its PE VWAP at the day's last frame too", async ({ browser }) => {
  test.setTimeout(120_000)
  const day = await dayOpened(browser, LAST_FRAME_DAY)
  const { last } = await compared(day, [])
  const middle = day.opened.chain.strikes[Math.floor(day.opened.chain.strikes.length / 2)]
  for (const width of WIDTHS) {
    expect(last.get(`${middle} ${width}`), `the last frame, stamped inside the last second, at ${width} s`).toEqual(expect.any(Number))
  }
  await day.context.close()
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
  const context = await browser.newContext({ baseURL: ORIGIN, viewport: VIEWPORT })
  const page = await context.newPage()
  await signedIn(page)
  await loaded(page, `/replay?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Watch the day' }).click()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await expect(clock).toHaveText('09:15:00')
  await page.getByRole('group', { name: 'Charts shown' }).getByRole('button', { name: 'Four charts' }).click()
  await expect(page.getByRole('region', { name: /^Chart \d$/ })).toHaveCount(4)
  const chart = page.getByRole('region', { name: 'Chart 1', exact: true })
  await chart.getByRole('combobox', { name: 'Chart of' }).selectOption({ label: 'Straddle at a strike' })
  await chart.getByRole('combobox', { name: 'Strike' }).selectOption({ label: '24,800' })
  await chart.getByRole('combobox', { name: 'Timeframe' }).selectOption({ label: '1s' })
  await chart.getByRole('button', { name: /^Indicators/ }).click()
  await chart.getByRole('checkbox', { name: 'VWAP' }).check()
  await page.keyboard.press('Escape')
  const shown = chart.locator('[data-vwap]')
  await expect(shown).toHaveText('VWAP unknown')
  await watchLegend(page)
  await page.getByRole('group', { name: 'Speed' }).getByRole('button', { name: '2x', exact: true }).click()
  await page.getByRole('button', { name: 'Play' }).click()
  await expect(shown).toHaveText(/^VWAP [\d,]+\.\d\d$/)
  await expect(clock).toHaveText(LAST_SECOND, { timeout: ENDED_WITHIN_MS })
  await expect(page.getByRole('button', { name: 'Play' })).toBeVisible()
  await expect(shown).toHaveText('VWAP unknown')
  const watched = await page.evaluate(() => {
    window.__legend.watching = false
    return window.__legend
  })
  expect(watched.texts.filter((text) => /^VWAP \d/.test(text)).length, `the value changed as the day played: ${watched.texts.join(' | ')}`).toBeGreaterThan(3)
  expect(watched.heights, "the legend's box keeps its height while VWAP appears, changes and goes").toHaveLength(1)
  await context.close()
})
