import { describe, expect, it } from 'vitest'
import {
  type ChartSource,
  holds,
  isIv,
  isOneSecurity,
  ivSource,
  isStrikeKind,
  legSource,
  nearestStrike,
  sameSource,
  sourceKey,
  sourceName,
} from '../../../src/replay/charts/source'
import { ATM, CE, CHAIN, FUTURE, HIGHER, HIGHER_CE, INDEX, PE } from '../fixtures'

const SPOT: ChartSource = { kind: 'spot' }
const CE_AT_ATM: ChartSource = { kind: 'ce', strike: ATM }
const PE_AT_ATM: ChartSource = { kind: 'pe', strike: ATM }
const STRADDLE: ChartSource = { kind: 'straddle', strike: ATM }
const SECURITY: ChartSource = { kind: 'security', security: FUTURE }

describe('an IV chart', () => {
  it('is named for the ATM or its strike and side', () => {
    expect(sourceName({ kind: 'atm_iv' }, 'NIFTY')).toBe('NIFTY ATM IV')
    expect(sourceName({ kind: 'ce_iv', strike: ATM }, 'NIFTY')).toBe('NIFTY 25,000 CE IV')
    expect(sourceName({ kind: 'pe_iv', strike: HIGHER }, 'NIFTY')).toBe('NIFTY 25,050 PE IV')
    expect(sourceKey({ kind: 'ce_iv', strike: ATM })).not.toBe(sourceKey(CE_AT_ATM))
  })

  it("is a leg's option's IV at its strike, and nothing for a leg that is no option", () => {
    expect(ivSource(CE)).toEqual({ kind: 'ce_iv', strike: ATM })
    expect(ivSource(PE)).toEqual({ kind: 'pe_iv', strike: ATM })
    expect(ivSource(FUTURE)).toBeNull()
  })

  it('carries no fills, no average price and no volume of a security', () => {
    for (const source of [{ kind: 'atm_iv' }, { kind: 'ce_iv', strike: ATM }] as const) {
      expect(isIv(source)).toBe(true)
      expect(holds(source, CE)).toBe(false)
      expect(isOneSecurity(source)).toBe(false)
    }
    expect(isIv(CE_AT_ATM)).toBe(false)
  })
})

describe('the name of a chart', () => {
  it('says what it draws, in rupees with no needless paise', () => {
    expect(sourceName(SPOT, 'NIFTY')).toBe('NIFTY spot')
    expect(sourceName({ kind: 'vix' }, 'NIFTY')).toBe('India VIX')
    expect(sourceName({ kind: 'atm_straddle' }, 'NIFTY')).toBe('NIFTY ATM straddle')
    expect(sourceName(STRADDLE, 'NIFTY')).toBe('NIFTY 25,000 straddle')
    expect(sourceName(CE_AT_ATM, 'NIFTY')).toBe('NIFTY 25,000 CE')
    expect(sourceName(PE_AT_ATM, 'NIFTY')).toBe('NIFTY 25,000 PE')
    expect(sourceName(SECURITY, 'NIFTY')).toBe('NIFTY future 2026-11-24')
  })

  it('tells one source from another by its strike and its security', () => {
    const all: ChartSource[] = [SPOT, { kind: 'vix' }, { kind: 'atm_straddle' }, STRADDLE, CE_AT_ATM, PE_AT_ATM, { kind: 'ce', strike: HIGHER }, SECURITY]
    expect(new Set(all.map(sourceKey)).size).toBe(all.length)
    expect(sameSource(CE_AT_ATM, { kind: 'ce', strike: ATM })).toBe(true)
    expect(sameSource(CE_AT_ATM, { kind: 'ce', strike: HIGHER })).toBe(false)
    expect(sameSource(CE_AT_ATM, PE_AT_ATM)).toBe(false)
  })

  it("names a side's own book on Strategy MTM, and tells it from the whole day and the other side", () => {
    const book: ChartSource = { kind: 'strategy_mtm', side: 1 }
    expect(sourceName({ kind: 'strategy_mtm' }, 'NIFTY')).toBe('Strategy MTM, gross')
    expect(sourceName(book, 'NIFTY')).toBe("Strategy MTM, gross, side 2's book")
    const all: ChartSource[] = [{ kind: 'strategy_mtm' }, book, { kind: 'strategy_mtm', side: 0 }]
    expect(new Set(all.map(sourceKey)).size).toBe(3)
  })
})

describe('the strike nearest the spot', () => {
  it('is the nearest one, the lower of two as near, as the engine takes it', () => {
    expect(nearestStrike(CHAIN.strikes, 2_501_000)).toBe(2_500_000)
    expect(nearestStrike(CHAIN.strikes, 2_503_000)).toBe(2_505_000)
    expect(nearestStrike(CHAIN.strikes, 2_502_500)).toBe(2_500_000)
    expect(nearestStrike(CHAIN.strikes, 1)).toBe(2_490_000)
    expect(nearestStrike(CHAIN.strikes, 9_000_000)).toBe(2_510_000)
  })

  it('is the middle of the day while the spot is unknown, and nothing with no strike', () => {
    expect(nearestStrike(CHAIN.strikes, null)).toBe(2_500_000)
    expect(nearestStrike([], 2_500_000)).toBeNull()
    expect(nearestStrike([], null)).toBeNull()
  })
})

describe("a leg's chart", () => {
  it('is the CE or the PE at its strike, and nothing for what has none', () => {
    expect(legSource(CE)).toEqual({ kind: 'ce', strike: ATM })
    expect(legSource(PE)).toEqual({ kind: 'pe', strike: ATM })
    expect(legSource(FUTURE)).toBeNull()
    expect(legSource(INDEX)).toBeNull()
  })

  it('is drawn on its own strike and side, on a straddle of its strike, and on no other strike', () => {
    expect(holds(CE_AT_ATM, CE)).toBe(true)
    expect(holds(CE_AT_ATM, PE)).toBe(false)
    expect(holds(CE_AT_ATM, HIGHER_CE)).toBe(false)
    expect(holds(PE_AT_ATM, PE)).toBe(true)
    expect(holds(STRADDLE, CE)).toBe(true)
    expect(holds(STRADDLE, PE)).toBe(true)
    expect(holds(STRADDLE, HIGHER_CE)).toBe(false)
    expect(holds(STRADDLE, FUTURE)).toBe(false)
  })

  it('is drawn on its own security and on no other', () => {
    expect(holds({ kind: 'security', security: CE }, CE)).toBe(true)
    expect(holds({ kind: 'security', security: CE }, PE)).toBe(false)
  })

  it('has an average price on a chart of one security only', () => {
    expect([CE_AT_ATM, PE_AT_ATM, SECURITY].map(isOneSecurity)).toEqual([true, true, true])
    expect([SPOT, STRADDLE, { kind: 'atm_straddle' } as const, { kind: 'vix' } as const].map(isOneSecurity)).toEqual([false, false, false, false])
  })

  it('knows which kinds need a strike', () => {
    expect(['ce', 'pe', 'straddle', 'spot', 'atm_straddle', 'security'].map(isStrikeKind)).toEqual([true, true, true, false, false, false])
  })
})
