import { type ChildProcess, execFileSync, spawn } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { mkdirSync, rmSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type APIRequestContext, expect, test } from '@playwright/test'
import { type VolumeSeries, createVolumeTally, marketVolumes } from '../../src/replay/charts/barVolume'
import { type Candle, type Drawn, NOTHING_DRAWN, advance, originOf } from '../../src/replay/charts/candles'
import { type DaySeries, type ReplaySeriesReply, daySeries } from '../../src/replay/charts/daySeries'
import { barsOf, closesOf, createIndicatorBook } from '../../src/replay/charts/indicatorLines'
import { ADMIN, csrfOf, signIn } from './support'

const repository = fileURLToPath(new URL('../../../', import.meta.url))
const port = Number(process.env.SSP_E2E_PORT ?? 31450) + 5
const ORIGIN = `http://127.0.0.1:${port}`
const ARCHIVE = `${repository}tests/fixtures/archive`
const DAY = '2026-09-01'
const WIDTHS = [1, 5, 60]
const FALLS = 2_465_000
const STARTED_WITHIN_MS = 60_000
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

test.beforeAll(async () => {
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
    await exited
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

async function legOf(request: APIRequestContext, opened: Opened, kind: 'ce' | 'pe', strike: number): Promise<Leg> {
  const price = daySeries(await read<ReplaySeriesReply>(request, `/api/v1/replays/${opened.replay_id}/series?of=${kind}&strike_paise=${strike}`))
  const { first_ts: from, last_ts: to } = opened.grid
  const path = `/api/v1/market/series?security_id=${price.security}&date=${DAY}&fields=volume&from_ts=${from}&to_ts=${to}`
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

test("the server's straddle VWAP is the app's own CE VWAP plus its PE VWAP, at a strike and at the ATM strike", async ({ browser }) => {
  test.setTimeout(120_000)
  const context = await browser.newContext({ baseURL: ORIGIN })
  const page = await context.newPage()
  await signIn(page)
  await expect(page.getByRole('button', { name: `Account: ${ADMIN.username}` })).toBeVisible()
  const request = page.request
  const made = await request.post('/api/v1/replays', { data: { date: DAY, underlying: 'NIFTY' }, headers: { 'X-SSP-CSRF': await csrfOf(page) } })
  expect(made.status(), await made.text()).toBe(201)
  const opened = (await made.json()) as Opened
  const id = opened.replay_id
  const origin = originOf(opened.grid.first_ts)
  const atm = await read<ReplaySeriesReply>(request, `/api/v1/replays/${id}/series?of=atm_straddle`)
  const atmStrikes = atm.strike ?? []
  const atTheMoney = new Set(atmStrikes.flatMap((strike) => (strike === null ? [] : [strike])))
  expect(atTheMoney.size, 'the ATM strike moves on the fixture day').toBeGreaterThan(1)
  const middle = opened.chain.strikes[Math.floor(opened.chain.strikes.length / 2)]
  const strikes = [...new Set([middle, FALLS, ...atTheMoney])]
  const legs = new Map<number, [Leg, Leg]>()
  for (const strike of strikes) {
    legs.set(strike, [await legOf(request, opened, 'ce', strike), await legOf(request, opened, 'pe', strike)])
  }
  let known = 0
  for (const width of WIDTHS) {
    const worked = new Map<number, (number | null)[]>()
    for (const strike of strikes) {
      const served = daySeries(await read(request, `/api/v1/replays/${id}/series?of=straddle_vwap&strike_paise=${strike}&width_seconds=${width}`))
      const [call, put] = legs.get(strike) ?? []
      if (call === undefined || put === undefined) {
        throw new Error(`no legs at ${strike}`)
      }
      const sum = added(chartVwaps(call, origin, width, served.ts), chartVwaps(put, origin, width, served.ts))
      expectSame(served.value, sum, `${strike} at ${width} s`)
      known += sum.filter((value) => value !== null).length
      worked.set(strike, sum)
    }
    const served = daySeries(await read(request, `/api/v1/replays/${id}/series?of=atm_straddle_vwap&width_seconds=${width}`))
    const sum = atmStrikes.map((strike, at) => (strike === null ? null : (worked.get(strike)?.[at] ?? null)))
    expectSame(served.value, sum, `the ATM straddle at ${width} s`)
  }
  expect(known, 'the check compares known values, not only unknown ones').toBeGreaterThan(40)
  await context.close()
})
