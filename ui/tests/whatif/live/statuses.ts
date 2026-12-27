import type { LiveSnapshot, LiveStatus, LiveUnderlying } from '../../../src/api/types/live'

export const TODAY = '2021-02-01'
const DAY_START = Date.parse(`${TODAY}T00:00:00+05:30`)

export function at(clock: string) {
  const [hours, minutes, seconds = 0] = clock.split(':').map(Number)
  return DAY_START + ((hours * 60 + minutes) * 60 + seconds) * 1000
}

export function underlying(name: string, more: Partial<LiveUnderlying> = {}): LiveUnderlying {
  return { underlying: name, expiry: '2021-02-04', minutes: 30, missing_minutes: [], refused: null, ...more }
}

export function snapshot(more: Partial<LiveSnapshot> = {}): LiveSnapshot {
  return { underlying: 'NIFTY', date: TODAY, minute_ts: at('15:29'), archive: null, ...more }
}

export const LIVE: LiveStatus = {
  now_ts: at('09:45:10'),
  date: TODAY,
  state: 'live',
  opens_ts: at('09:15'),
  closes_ts: at('15:30'),
  missing_settings: [],
  unusable_settings: [],
  waiting_for: null,
  expected_ts: null,
  reason: null,
  since_ts: at('09:10:02'),
  last_price: { ts: at('09:45:08'), from: 'line' },
  underlyings: [underlying('NIFTY')],
  snapshots: [],
  warnings: [],
}

const BEFORE = { since_ts: null, last_price: null, underlyings: [] }

export const OFF: LiveStatus = { ...LIVE, ...BEFORE, state: 'off', missing_settings: ['SSP_LIVE_TOKEN_URL', 'SSP_LIVE_KITE_API_KEY'] }
export const FROM_THE_FILE: LiveStatus = {
  ...LIVE,
  reason: 'not_set_up',
  last_price: { ts: at('09:45:08'), from: 'file' },
  missing_settings: OFF.missing_settings,
}
export const NO_SESSION: LiveStatus = { ...LIVE, ...BEFORE, state: 'no_session', opens_ts: null, closes_ts: null, reason: 'no_session' }
export const WAITING: LiveStatus = { ...LIVE, ...BEFORE, state: 'waiting', waiting_for: 'token', expected_ts: at('08:32:07') }
export const STOPPED: LiveStatus = { ...LIVE, state: 'stopped', reason: 'line_lost' }
export const CLOSED: LiveStatus = { ...LIVE, state: 'closed', snapshots: [snapshot()] }
