import { vi } from 'vitest'
import type {
  ClosedTrade,
  Instrument,
  ReplayChain,
  ReplayEvent,
  ReplayFill,
  ReplayGrid,
  ReplayPosition,
  ReplayState,
} from '../../src/api/types/replay'

export const T0 = Date.UTC(2026, 9, 29, 3, 45)
export const SECOND = 1000
export const GAP_FROM = T0 + 600 * SECOND
export const GAP_TO = T0 + 640 * SECOND
export const GRID: ReplayGrid = {
  first_ts: T0,
  last_ts: T0 + 22_500 * SECOND,
  seconds: 22_460,
  gaps: [[GAP_FROM, GAP_TO]],
}
export const ATM = 2_500_000
export const HIGHER = 2_505_000
export const CHAIN: ReplayChain = { expiry: '2026-11-03', strikes: [2_490_000, 2_495_000, ATM, HIGHER, 2_510_000] }

export function option(id: number, strike: number, side: 'CE' | 'PE'): Instrument {
  return {
    security_id: id,
    key: `OPT:NFO:NIFTY:2026-11-03:${strike}:${side}`,
    kind: 'OPT',
    underlying: 'NIFTY',
    expiry: '2026-11-03',
    strike_paise: strike,
    option_type: side,
    first_date: '2026-10-01',
    last_date: '2026-11-03',
  }
}

export const CE = option(72, ATM, 'CE')
export const PE = option(73, ATM, 'PE')
export const HIGHER_CE = option(74, HIGHER, 'CE')
export const INDEX: Instrument = {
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
export const FUTURE: Instrument = { ...INDEX, security_id: 9, key: 'FUT:NFO:NIFTY:2026-11-24', kind: 'FUT', expiry: '2026-11-24' }
export const VIX: Instrument = { ...INDEX, security_id: 2, key: 'IDX:NSE:INDIAVIX', underlying: 'INDIAVIX' }

export function at(seconds: number) {
  return T0 + seconds * SECOND
}

export function state(seconds: number, overrides: Partial<ReplayState> = {}): ReplayState {
  return {
    ts: at(seconds),
    speed: 60,
    playing: true,
    spot_paise: ATM + seconds,
    vix_x100: 1425,
    positions: [],
    closed: [],
    pnl: { realised_paise: 0, unrealised_paise: 0, charges_paise: 0, slippage_paise: null, slippage_pct_paise: null },
    chain_version: 1,
    ...overrides,
  }
}

export function fill(seconds: number, overrides: Partial<ReplayFill> = {}): ReplayFill {
  return {
    ts: at(seconds),
    leg: 0,
    security_id: CE.security_id,
    side: 'sell',
    qty: 65,
    price_paise: 10_170,
    reason: 'entry',
    ...overrides,
  }
}

export function event(seconds: number, overrides: Partial<ReplayEvent> = {}): ReplayEvent {
  return { ts: at(seconds), kind: 're_entry_armed', leg: null, security_id: null, detail: '{"on":"stop_loss"}', ...overrides }
}

export function position(overrides: Partial<ReplayPosition> = {}): ReplayPosition {
  return { leg: 0, security_id: CE.security_id, qty: -65, avg_paise: 10_170, ltp_paise: 9_000, pnl_paise: 76_050, ...overrides }
}

export function trade(overrides: Partial<ClosedTrade> = {}): ClosedTrade {
  return {
    leg: 0,
    security_id: CE.security_id,
    qty: -65,
    entry_ts: at(300),
    entry_paise: 10_170,
    exit_ts: at(900),
    exit_paise: 12_000,
    reason: 'stop_loss',
    pnl_paise: -118_950,
    ...overrides,
  }
}

export function instrumentsOf(...found: Instrument[]): ReadonlyMap<number, Instrument> {
  return new Map(found.map((each) => [each.security_id, each] as const))
}

const FRAME_STEP_MS = 400

export function stubFrames() {
  let clock = 0
  let waiting = new Map<number, FrameRequestCallback>()
  let next = 0
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
    next += 1
    waiting.set(next, callback)
    return next
  })
  vi.stubGlobal('cancelAnimationFrame', (handle: number) => {
    waiting.delete(handle)
  })
  return {
    waiting: () => waiting.size,
    run(step = FRAME_STEP_MS) {
      clock += step
      const due = [...waiting.values()]
      waiting = new Map()
      due.forEach((callback) => callback(clock))
    },
  }
}
