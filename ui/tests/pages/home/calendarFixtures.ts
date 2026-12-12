import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Catalogue, UnderlyingEntry } from '../../../src/api/types'
import type { CandleDay, CandleDays, MarketDay } from '../../../src/api/types/market'
import { type Route, json } from '../admin/serve'
import { CATALOGUE_PATH, renderHome } from './homeFixtures'

export const NIFTY_DAYS = 'GET /api/v1/market/days?source=index:NIFTY'
export const BANKNIFTY_DAYS = 'GET /api/v1/market/days?source=index:BANKNIFTY'
export const NIFTY_MINUTES = 'GET /api/v1/market/candle-days?source=index:NIFTY'
export const NO_FILE = 'no file (a holiday or not saved)'
const FAILED: Route = json({ error: { code: 'internal', message: 'the server failed' } }, 500)

export function switchable(good: Route) {
  let failing = false
  const route: Route = (body) => (failing ? FAILED(body) : good(body))
  return { route, fail: (on: boolean) => (failing = on) }
}

function underlying(name: string, kind: 'index' | 'stock', instruments: ('spot' | 'options' | 'equity')[]): UnderlyingEntry {
  return {
    name,
    kind,
    exchange: 'NSE',
    instruments: instruments.map((instrument) => ({
      instrument,
      source: `INDICES/${name}`,
      first_date: '2026-09-30',
      last_date: '2026-11-03',
      days: 5,
    })),
    untrusted_days: [],
    unregistered_days: [],
    backtestable: true,
    reasons: [],
  }
}

export const CHAINS: Catalogue = {
  as_of_ts: 0,
  range: null,
  include_untrusted_days: false,
  underlyings: [
    underlying('BANKNIFTY', 'index', ['spot', 'options']),
    underlying('INDIAVIX', 'index', ['spot']),
    underlying('NIFTY', 'index', ['spot', 'options']),
    underlying('RELIANCE', 'stock', ['equity']),
  ],
}

export function day(date: string, patch: Partial<MarketDay> = {}): MarketDay {
  return { date, in_store: false, seconds: null, expiry: null, schema_version: 2, axis_trusted: true, ...patch }
}

export const DAYS = [
  day('2026-11-03', { expiry: '2026-11-03', in_store: true, seconds: 22500 }),
  day('2026-11-02', { expiry: '2026-11-10' }),
  day('2026-09-30', { expiry: '2026-09-30' }),
  day('2026-10-19', { expiry: '2026-10-20', in_store: true, seconds: 22500 }),
  day('2026-10-20', { expiry: '2026-10-20', schema_version: 1, axis_trusted: false }),
  day('2026-10-21', { expiry: '2026-10-27' }),
]

export function minuteDays(days: CandleDay[], patch: Partial<CandleDays> = {}): CandleDays {
  return {
    source: 'index:NIFTY',
    timeframe: '1MIN',
    step_seconds: 60,
    days,
    skipped: { partial: 0, misnamed: 0, wrong_year: 0 },
    unreadable: [],
    reason: null,
    ...patch,
  }
}

export function withDays(routes: Parameters<typeof renderHome>[0] = {}) {
  return renderHome({ [CATALOGUE_PATH]: json(CHAINS), [NIFTY_DAYS]: json({ days: DAYS }), ...routes })
}

export async function calendar() {
  const box = await screen.findByRole('region', { name: 'Data calendar' })
  await within(box).findByRole('table')
  return box
}

export async function step(box: HTMLElement, name: 'Previous month' | 'Next month', times = 1) {
  for (let done = 0; done < times; done += 1) {
    await userEvent.click(within(box).getByRole('button', { name }))
  }
}
