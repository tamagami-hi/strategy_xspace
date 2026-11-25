import { describe, expect, it } from 'vitest'
import { fieldOf } from '../../../src/replay/charts/fields'
import { CE, FUTURE, INDEX, VIX } from '../fixtures'

describe('fieldOf', () => {
  it("names the field each kind of security is read by, as the feed's fields do", () => {
    expect(fieldOf(INDEX)).toBe('spot_price')
    expect(fieldOf(VIX)).toBe('vix')
    expect(fieldOf(CE)).toBe('ltp')
    expect(fieldOf(FUTURE)).toBe('ltp')
    expect(fieldOf({ ...INDEX, key: 'EQ:NSE:RELIANCE', kind: 'EQ' })).toBe('ltp')
  })
})
