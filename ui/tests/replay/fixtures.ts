import { vi } from 'vitest'
import type { ReplayFill, ReplayGrid, ReplayState } from '../../src/api/types/replay'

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

export function state(seconds: number, overrides: Partial<ReplayState> = {}): ReplayState {
  return {
    ts: T0 + seconds * SECOND,
    speed: 60,
    playing: true,
    spot_paise: 2_500_000 + seconds,
    vix_x100: 1425,
    chart_points: [],
    positions: [],
    pnl: { realised_paise: 0, unrealised_paise: 0, charges_paise: 0, slippage_paise: null, slippage_pct_paise: null },
    chain_version: 1,
    ...overrides,
  }
}

export function point(seconds: number, price = 2_500_000) {
  return { ts: T0 + seconds * SECOND, price_paise: price }
}

export function fill(seconds: number, overrides: Partial<ReplayFill> = {}): ReplayFill {
  return {
    ts: T0 + seconds * SECOND,
    leg: 1,
    security_id: 72,
    side: 'sell',
    qty: 65,
    price_paise: 10_170,
    reason: 'entry',
    ...overrides,
  }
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
