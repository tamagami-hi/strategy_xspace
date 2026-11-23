import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Catalogue, MarketStatus } from '../../src/api/types'
import { type Route, type Sent, json } from '../pages/admin/serve'
import { FakeEventSource } from '../support/fakeEventSource'
import { CLOSED, renderAt } from '../support/routed'
import { GRID, T0 } from './fixtures'

export const DAY = '2026-10-29'
export const PATH = `/replay?date=${DAY}&underlying=NIFTY`
export const SPOT_PATH = `/api/v1/market/instruments?q=NIFTY&kind=IDX&date=${DAY}&limit=20`
export const CLOSE_TS = Date.UTC(2026, 10, 4, 10, 10)
export const SESSION: MarketStatus = {
  ...CLOSED,
  trading_day: true,
  session_open: true,
  opens_ts: Date.UTC(2026, 10, 4, 3, 45),
  closes_ts: CLOSE_TS,
  hold_on: true,
  work_held: true,
}
export const UNHELD_SESSION: MarketStatus = { ...SESSION, hold_on: false, work_held: false }

const CATALOGUE: Catalogue = {
  as_of_ts: 0,
  range: null,
  include_untrusted_days: false,
  underlyings: [
    {
      name: 'NIFTY',
      kind: 'index',
      exchange: 'NSE',
      instruments: [],
      untrusted_days: [],
      unregistered_days: [],
      backtestable: true,
      reasons: [],
    },
  ],
}
const SPOT = {
  security_id: 1,
  key: 'IDX:NSE:NIFTY',
  kind: 'IDX',
  underlying: 'NIFTY',
  expiry: null,
  strike_paise: null,
  option_type: null,
  first_date: '2026-01-01',
  last_date: '2026-10-30',
}
const DAYS = {
  days: [
    { date: '2026-08-20', in_store: false, seconds: null, expiry: '2026-08-25', schema_version: 1, axis_trusted: false },
    { date: DAY, in_store: true, seconds: 22_460, expiry: '2026-11-03', schema_version: 2, axis_trusted: true },
  ],
}

export function seriesPath(toTs: number, field = 'spot_price', security = 1) {
  return `/api/v1/market/series?security_id=${security}&date=${DAY}&fields=${field}&from_ts=${T0}&to_ts=${toTs}`
}

export function replayRoutes(overrides: Record<string, Route> = {}): Record<string, Route> {
  return {
    'GET /api/v1/market/underlyings': json(CATALOGUE),
    'GET /api/v1/market/days?source=index:NIFTY': json({ ...DAYS }),
    [`GET ${SPOT_PATH}`]: json({ items: [SPOT], next_cursor: null, total: 1 }),
    [`GET ${seriesPath(T0)}`]: json({ rows: [{ ts: T0, spot_price: 2_500_000 }], gaps: [] }),
    'GET /api/v1/strategies?limit=500': json({ items: [], next_cursor: null, total: 0 }),
    'GET /api/v1/brokerage-plans': json({ items: [] }),
    'POST /api/v1/replays': json({ replay_id: 'r1', grid: GRID }, 201),
    'GET /api/v1/replays/r1': json({ ts: T0, speed: 1, playing: false, spot_paise: 2_500_000, vix_x100: 1425, chart_points: [], positions: [], pnl: null, chain_version: 0 }),
    'POST /api/v1/replays/r1/control': json({ state: {} }),
    'DELETE /api/v1/replays/r1': () => new Response(null, { status: 204 }),
    ...overrides,
  }
}

export function streamOf(id = 'r1') {
  const found = FakeEventSource.opened.find((each) => each.url === `/api/v1/replays/${id}/stream`)
  if (!found) {
    throw new Error(`no stream was opened for ${id}`)
  }
  return found
}

export function controls(sent: Sent[]) {
  return sent.filter((each) => each.path.endsWith('/control')).map((each) => each.body)
}

export async function pressWatch() {
  await userEvent.click(await screen.findByRole('button', { name: 'Watch the day' }))
}

export async function watch(path = PATH, routes: Record<string, Route> = replayRoutes()) {
  const rendered = renderAt(path, routes)
  await screen.findByRole('option', { name: /2026-10-29/ })
  await pressWatch()
  await screen.findByRole('timer', { name: 'Replay clock' })
  return { ...rendered, stream: streamOf() }
}
