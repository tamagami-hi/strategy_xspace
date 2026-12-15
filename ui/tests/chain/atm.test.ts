import { describe, expect, it } from 'vitest'
import type { Chain } from '../../src/api/types/market'
import { NO_SPOT, OFF_AXIS, atmOf } from '../../src/chain/atm'

function chainOf(strikes: number[], spot: number | null): Chain {
  return {
    ts: 0,
    spot_paise: spot,
    vix_x100: null,
    expiry: null,
    forward_paise: null,
    risk_free_rate_ppb: null,
    strikes: strikes.map((strike) => ({ strike_paise: strike, ce: null, pe: null })),
  }
}

const UNEVEN = [2_400_000, 2_410_000, 2_450_000, 2_451_000]

describe('atmOf', () => {
  it('takes the nearest listed strike inside the axis, a tie taking the lower', () => {
    expect(atmOf(chainOf(UNEVEN, 2_430_000))).toEqual({ strike: 2_410_000, why: null })
    expect(atmOf(chainOf(UNEVEN, 2_430_001))).toEqual({ strike: 2_450_000, why: null })
  })

  it('measures half the gap between the two outermost strikes on the spot side', () => {
    expect(atmOf(chainOf(UNEVEN, 2_395_000)).strike).toBe(2_400_000)
    expect(atmOf(chainOf(UNEVEN, 2_394_999))).toEqual({ strike: null, why: OFF_AXIS })
    expect(atmOf(chainOf(UNEVEN, 2_451_500)).strike).toBe(2_451_000)
    expect(atmOf(chainOf(UNEVEN, 2_451_501))).toEqual({ strike: null, why: OFF_AXIS })
  })

  it('reads a lone strike as ATM only at its own spot, and no spot as no ATM', () => {
    expect(atmOf(chainOf([2_450_000], 2_450_000)).strike).toBe(2_450_000)
    expect(atmOf(chainOf([2_450_000], 2_450_001))).toEqual({ strike: null, why: OFF_AXIS })
    expect(atmOf(chainOf(UNEVEN, null))).toEqual({ strike: null, why: NO_SPOT })
  })
})
