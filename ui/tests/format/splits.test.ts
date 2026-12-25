import { describe, expect, it } from 'vitest'
import { factorOf, ratioText, splitText, type SplitRatio } from '../../src/format/splits'

const SPLIT: SplitRatio = { symbol: 'VEDL', first_day: '2026-04-30', new_shares: 13_317, old_shares: 5_000, kind: 'split' }

describe('how a split, a bonus, a rights issue and a demerger are named', () => {
  it('names a rights issue and a demerger by their factor', () => {
    expect(ratioText({ ...SPLIT, event: 'demerger' })).toBe('× 2.6634 demerger')
    expect(ratioText({ ...SPLIT, new_shares: 1_361, old_shares: 1_250, event: 'rights' })).toBe('× 1.0888 rights issue')
    expect(splitText({ ...SPLIT, event: 'demerger' })).toBe('demerger of 2026-04-30')
  })

  it('names a split and a bonus by their shares, as before', () => {
    expect(splitText({ ...SPLIT, new_shares: 2, old_shares: 1, kind: 'bonus', event: null })).toBe('1:1 bonus of 2026-04-30')
    expect(ratioText({ ...SPLIT, new_shares: 20, old_shares: 1 })).toBe('20-for-1 split')
    expect(ratioText({ ...SPLIT, new_shares: 2, old_shares: 1, kind: null })).toBe('2-for-1 split or bonus')
  })

  it('writes a factor back as it was typed, to six places', () => {
    expect(factorOf(SPLIT)).toBe('2.6634')
    expect(factorOf({ new_shares: 1_031_476, old_shares: 1_000_000 })).toBe('1.031476')
  })
})
