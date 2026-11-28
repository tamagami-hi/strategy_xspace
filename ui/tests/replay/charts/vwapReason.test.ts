import { describe, expect, it } from 'vitest'
import type { Instrument } from '../../../src/api/types/replay'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { MINUTE_VWAP, NOT_NAMED, NO_VOLUME, STRADDLE_VWAP, atmVwapNote, vwapNote, vwapUnavailable } from '../../../src/replay/charts/usePaneIndicators'

function instrument(kind: Instrument['kind'], key: string): Instrument {
  return { security_id: 13, key, kind, underlying: 'NIFTY', expiry: null, strike_paise: null, option_type: null, first_date: '2026-09-01', last_date: '2026-11-26' }
}

const NAMED: DaySeries = { ts: [], value: [], strike: null, security: 72 }
const UNNAMED: DaySeries = { ts: [], value: [], strike: null }

describe("why a chart's VWAP cannot be drawn", () => {
  it('names nothing for a traded security: an option with its id, a future, a stock picked as another security', () => {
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

  it("says how each VWAP is computed, Spike's one-minute bars weighted by the minute's volume (UI-9)", () => {
    expect(vwapUnavailable({ kind: 'straddle', strike: 2_500_000 }, UNNAMED)).toBeNull()
    expect(vwapUnavailable({ kind: 'atm_straddle' }, UNNAMED)).toBeNull()
    expect(vwapNote({ kind: 'ce', strike: 2_500_000 })).toBe(MINUTE_VWAP)
    expect(MINUTE_VWAP).toMatch(/one-minute bars from 09:15: each minute's last price, weighted by the volume traded in that minute/)
    expect(vwapNote({ kind: 'straddle', strike: 2_500_000 })).toBe(STRADDLE_VWAP)
    expect(STRADDLE_VWAP).toMatch(/CE plus PE at its last second with both priced, weighted by the smaller of the two legs' volume/)
    for (const note of [MINUTE_VWAP, STRADDLE_VWAP]) {
      expect(note).toMatch(/The first minute, and a minute whose volume is missing or fell, weighs nothing/)
      expect(note).toMatch(/Each candle shows the VWAP of the last minute finished by its end, the same at every timeframe/)
    }
    expect(vwapNote({ kind: 'atm_straddle' })).toBe(atmVwapNote())
    expect(atmVwapNote()).toBe(
      `${STRADDLE_VWAP} On the ATM straddle each minute is the strike ATM at its last priced second, and one total carries on through every change of strike.`,
    )
  })

  it('says an option line names no security yet, rather than calling it an index', () => {
    expect(vwapUnavailable({ kind: 'pe', strike: 2_500_000 }, UNNAMED)).toBe(NOT_NAMED)
  })
})
