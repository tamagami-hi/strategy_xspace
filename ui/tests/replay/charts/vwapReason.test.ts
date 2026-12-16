import { describe, expect, it } from 'vitest'
import type { Instrument } from '../../../src/api/types/replay'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { NOT_NAMED, NO_VOLUME, vwapUnavailable } from '../../../src/replay/charts/usePaneIndicators'

function instrument(kind: Instrument['kind'], key: string): Instrument {
  return { key, kind, exchange: 'NSE', underlying: 'NIFTY', expiry: null, strike_paise: null, option_type: null, first_date: '2026-09-01', last_date: '2026-11-26' }
}

const NAMED: DaySeries = { ts: [], value: [], strike: null, key: 'OPT:NFO:NIFTY:2026-11-03:2500000:CE' }
const UNNAMED: DaySeries = { ts: [], value: [], strike: null }

describe("why a chart's VWAP cannot be drawn", () => {
  it('names nothing for a traded security: an option with its key, a future, a stock picked as another security', () => {
    expect(vwapUnavailable({ kind: 'ce', strike: 2_500_000 }, NAMED)).toBeNull()
    expect(vwapUnavailable({ kind: 'future', security: instrument('FUT', 'FUT:NFO:NIFTY:2026-12-29') }, undefined)).toBeNull()
    expect(vwapUnavailable({ kind: 'security', security: instrument('EQ', 'EQ:NSE:INFY') }, undefined)).toBeNull()
  })

  it('says an index has no volume, also when it is picked as another security', () => {
    expect(vwapUnavailable({ kind: 'spot' }, UNNAMED)).toBe(NO_VOLUME)
    expect(vwapUnavailable({ kind: 'security', security: instrument('IDX', 'IDX:NSE:INDIAVIX') }, undefined)).toBe(NO_VOLUME)
  })

  it('names the charts that carry volume, so an index chart says where VWAP can be ticked', () => {
    expect(vwapUnavailable({ kind: 'spot' }, UNNAMED)).toMatch(/a CE, a PE, a straddle, a future or a stock/)
    expect(vwapUnavailable({ kind: 'atm_iv' }, UNNAMED)).toMatch(/a CE, a PE, a straddle, a future or a stock/)
  })

  it('offers VWAP on a straddle and the ATM straddle', () => {
    expect(vwapUnavailable({ kind: 'straddle', strike: 2_500_000 }, UNNAMED)).toBeNull()
    expect(vwapUnavailable({ kind: 'atm_straddle' }, UNNAMED)).toBeNull()
  })

  it('says an option line names no security yet, rather than calling it an index', () => {
    expect(vwapUnavailable({ kind: 'pe', strike: 2_500_000 }, UNNAMED)).toBe(NOT_NAMED)
  })

  it('draws every traded line\'s VWAP on a candle day, worked from minutes, and says an index has no volume', () => {
    expect(vwapUnavailable({ kind: 'straddle', strike: 2_500_000 }, UNNAMED, 'index')).toBeNull()
    expect(vwapUnavailable({ kind: 'atm_straddle' }, UNNAMED, 'index')).toBeNull()
    expect(vwapUnavailable({ kind: 'ce', strike: 2_500_000 }, UNNAMED, 'index')).toBeNull()
    expect(vwapUnavailable({ kind: 'pe', strike: 2_500_000 }, UNNAMED, 'index')).toBeNull()
    expect(vwapUnavailable({ kind: 'future', security: instrument('FUT', 'FUT:NFO:NIFTY:2026-12-29') }, undefined, 'index')).toBeNull()
    expect(vwapUnavailable({ kind: 'spot' }, UNNAMED, 'stock')).toBeNull()
    expect(vwapUnavailable({ kind: 'spot' }, UNNAMED, 'index')).toBe(NO_VOLUME)
    expect(vwapUnavailable({ kind: 'vix' }, UNNAMED, 'index')).toBe(NO_VOLUME)
    expect(vwapUnavailable({ kind: 'atm_iv' }, UNNAMED, 'index')).toBe(NO_VOLUME)
  })
})
