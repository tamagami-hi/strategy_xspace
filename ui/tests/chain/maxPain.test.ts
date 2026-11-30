import { describe, expect, it } from 'vitest'
import type { Chain, ChainSide, ChainStrike } from '../../src/api/types/market'
import { maxPain, payouts } from '../../src/chain/maxPain'

function side(oi: number | null): ChainSide {
  return { security_id: 1, ltp_paise: 100, bid_paise: 100, ask_paise: 110, oi, volume: 1, iv: 0.1, delta: 0.5 }
}

function strike(rupees: number, callOi: number | null, putOi: number | null): ChainStrike {
  return { strike_paise: rupees * 100, ce: side(callOi), pe: side(putOi) }
}

function chainOf(strikes: ChainStrike[]): Chain {
  return { ts: 0, spot_paise: 11_200, vix_x100: null, expiry: '2026-12-01', forward_paise: null, risk_free_rate_ppb: null, strikes }
}

const BY_HAND = chainOf([strike(90, 1000, null), strike(100, 10, 5), strike(110, 20, 15), strike(120, 5, 30)])

describe('max pain', () => {
  it("adds up what each strike's holders are paid at each candidate expiry, worked by hand", () => {
    expect(payouts(BY_HAND)).toEqual([
      { strikePaise: 10_000, payout: 15n * 1_000n + 30n * 2_000n },
      { strikePaise: 11_000, payout: 10n * 1_000n + 30n * 1_000n },
      { strikePaise: 12_000, payout: 10n * 2_000n + 20n * 1_000n },
    ])
  })

  it('is the strike of the least payout, a tie taking the lower, and counts the strikes it read and left out', () => {
    expect(maxPain(BY_HAND)).toEqual({ strikePaise: 11_000, read: 3, leftOut: 1 })
    expect(maxPain(chainOf(BY_HAND.strikes.toReversed()))).toEqual({ strikePaise: 11_000, read: 3, leftOut: 1 })
  })

  it('never reads an unknown open interest as 0, which would make the left-out strike max pain', () => {
    const asZero = chainOf([strike(90, 1000, 0), ...BY_HAND.strikes.slice(1)])
    expect(maxPain(asZero).strikePaise).toBe(9_000)
    expect(maxPain(BY_HAND).strikePaise).toBe(11_000)
  })

  it('leaves out a strike with a side absent', () => {
    const absent = chainOf([{ strike_paise: 9_000, ce: side(1000), pe: null }, ...BY_HAND.strikes.slice(1)])
    expect(maxPain(absent)).toEqual({ strikePaise: 11_000, read: 3, leftOut: 1 })
  })

  it('is unknown with no open interest on any strike read, or no strike read at all', () => {
    expect(maxPain(chainOf([strike(100, 0, 0), strike(110, 0, 0)]))).toEqual({ strikePaise: null, read: 2, leftOut: 0 })
    expect(maxPain(chainOf([strike(100, null, 5)]))).toEqual({ strikePaise: null, read: 0, leftOut: 1 })
    expect(maxPain(chainOf([]))).toEqual({ strikePaise: null, read: 0, leftOut: 0 })
  })
})
