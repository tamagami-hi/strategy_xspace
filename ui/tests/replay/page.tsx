import { act, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Catalogue, InstrumentEntry, MarketStatus } from '../../src/api/types'
import type { ReplayControl, ReplayState } from '../../src/api/types/replay'
import { type Later, type Route, type Sent, json } from '../pages/admin/serve'
import { FakeEventSource } from '../support/fakeEventSource'
import { CLOSED, renderAt } from '../support/routed'
import { ATM, CHAIN, GRID, T0, state, stubFrames } from './fixtures'

export const DAY = '2026-10-29'
export const PATH = `/replay?date=${DAY}&underlying=NIFTY`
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

export const OPTIONS: InstrumentEntry = {
  instrument: 'options',
  source: 'INDICES/NIFTY',
  first_date: '2026-10-19',
  last_date: '2026-10-29',
  days: 7,
  trusted_days: 7,
  backtestable: true,
  reasons: [],
}
export const CATALOGUE: Catalogue = {
  as_of_ts: 0,
  range: null,
  include_untrusted_days: false,
  underlyings: [
    {
      name: 'NIFTY',
      kind: 'index',
      exchange: 'NSE',
      instruments: [OPTIONS],
      untrusted_days: [],
      unscanned_days: [],
      backtestable: true,
      reasons: [],
    },
  ],
}
const DAYS = {
  days: [
    { date: '2026-08-20', in_store: false, seconds: null, expiry: '2026-08-25', schema_version: 1, axis_trusted: false },
    { date: '2026-10-28', in_store: false, seconds: null, expiry: '2026-11-03', schema_version: 2, axis_trusted: true },
    { date: DAY, in_store: true, seconds: 22_460, expiry: '2026-11-03', schema_version: 2, axis_trusted: true },
  ],
}
const STRATEGIES = {
  items: [{ id: 's1', name: 'straddle', latest_version: 3, updated_ts: 0, runs: 1, underlyings: ['NIFTY'] }],
  next_cursor: null,
  total: 1,
}
const STRATEGY = {
  id: 's1',
  name: 'straddle',
  latest_version: 3,
  versions: [3, 2, 1].map((version) => ({ version, created_ts: 0, underlying: 'NIFTY' })),
}
export const PICKING: Record<string, Route> = {
  'GET /api/v1/strategies?limit=500': json(STRATEGIES),
  'GET /api/v1/strategies/s1': json(STRATEGY),
  'GET /api/v1/strategies/s1/versions/3': json({ version: 3, spec: {} }),
}

export const CONTROL = 'POST /api/v1/replays/r1/control'

export function standIn(start: ReplayState = state(0, { playing: false })) {
  const published: ReplayState[] = []
  const after = (now: ReplayState, control: ReplayControl): ReplayState => {
    switch (control.action) {
      case 'play':
        return { ...now, playing: now.ts < GRID.last_ts }
      case 'pause':
        return { ...now, playing: false }
      case 'seek':
        return { ...now, ts: control.ts, chain_version: now.chain_version + 1 }
      default:
        return now
    }
  }
  const route: Route = (body) => {
    published.push(after(published.at(-1) ?? start, body as ReplayControl))
    return Response.json({ state: published.at(-1) })
  }
  return { route, published }
}

export function futuresPath(underlying: string, date = DAY, kind: 'FUT' | 'SFUT' = 'FUT') {
  return `/api/v1/market/instruments?underlying=${encodeURIComponent(underlying)}&kind=${kind}&date=${date}&limit=12`
}

export function seriesPath(of: string, strike?: number) {
  return `/api/v1/replays/r1/series?of=${of}${strike === undefined ? '' : `&strike_paise=${strike}`}`
}

export function dayOf(values: (number | null)[], from = 0) {
  return { from_ts: T0, after: values.map((_, index) => from + index), value: values }
}

export function rising(count: number, from = ATM) {
  return Array.from({ length: count }, (_, second) => from + second)
}

export function openedReply(id = 'r1', more: object = {}) {
  return { replay_id: id, grid: GRID, chain: CHAIN, ...more }
}

export function replayRoutes<Answer extends Route | Later = Route>(overrides: Record<string, Answer> = {}): Record<string, Route | Answer> {
  return {
    'GET /api/v1/market/underlyings': json(CATALOGUE),
    'GET /api/v1/market/days?source=index:NIFTY': json({ ...DAYS }),
    [`GET ${futuresPath('NIFTY')}`]: json({ items: [], next_cursor: null, total: 0 }),
    [`GET ${seriesPath('spot')}`]: json(dayOf(rising(400))),
    'GET /api/v1/strategies?limit=500': json({ items: [], next_cursor: null, total: 0 }),
    'GET /api/v1/brokerage-plans': json({ items: [] }),
    'POST /api/v1/replays': json(openedReply(), 201),
    'GET /api/v1/replays/r1': json({
      ts: T0,
      speed: 1,
      playing: false,
      spot_paise: ATM,
      vix_x100: 1425,
      positions: [],
      closed: [],
      pnl: null,
      chain_version: 0,
    }),
    [CONTROL]: standIn().route,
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

export function seriesRead(sent: Sent[]) {
  return sent.filter((each) => each.path.includes('/series')).map((each) => each.path)
}

export async function pressWatch() {
  await userEvent.click(await screen.findByRole('button', { name: 'Watch the day' }))
}

export async function changeTheDay() {
  await userEvent.click(screen.getByRole('button', { name: 'Change the day' }))
}

export async function pickTheStraddle() {
  await screen.findByRole('option', { name: 'straddle (NIFTY)' })
  await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
  await screen.findByRole('option', { name: 'version 3' })
}

async function watching(path: string, routes: Record<string, Route | Later>, before: () => Promise<void>) {
  const rendered = renderAt(path, routes)
  await screen.findByRole('option', { name: /2026-10-29/ })
  await before()
  await pressWatch()
  await screen.findByRole('timer', { name: 'Replay clock' })
  return { ...rendered, stream: streamOf() }
}

export function watch(path = PATH, routes: Record<string, Route | Later> = replayRoutes()) {
  return watching(path, routes, () => Promise.resolve())
}

export function watchWithTheStraddle(routes: Record<string, Route> = {}) {
  return watching(PATH, replayRoutes({ ...PICKING, ...routes }), pickTheStraddle)
}

export function sender(stream: FakeEventSource, frames: ReturnType<typeof stubFrames>) {
  return (...events: [kind: string, data: unknown][]) =>
    act(() => {
      events.forEach(([kind, data]) => stream.send(kind, data))
      frames.run()
    })
}
