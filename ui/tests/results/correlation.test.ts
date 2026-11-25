import { describe, expect, it } from 'vitest'
import { MIN_SHARED_DAYS, correlation, correlationText } from '../../src/results/correlation'

describe('the correlation of two daily series', () => {
  it('gives no number below the shared days it needs, and says why', () => {
    const few = correlation([1, 2, 3, 4], [2, 4, 6, 8])
    expect(few).toEqual({ value: null, n: MIN_SHARED_DAYS - 1 })
    expect(correlationText(few)).toBe('too few shared days')
  })

  it('counts only the days both runs have', () => {
    const left = [1, 2, null, 4, 5, 6, null]
    const right = [2, 4, 6, null, 10, 12, 14]
    expect(correlation(left, right).n).toBe(4)
  })

  it('reads a perfect relationship in either direction', () => {
    expect(correlation([1, 2, 3, 4, 5], [2, 4, 6, 8, 10]).value).toBeCloseTo(1)
    expect(correlation([1, 2, 3, 4, 5], [10, 8, 6, 4, 2]).value).toBeCloseTo(-1)
  })

  it('has no number for a series that never moves, and says that is why', () => {
    const flat = correlation([3, 3, 3, 3, 3], [1, 2, 3, 4, 5])
    expect(flat).toEqual({ value: null, n: 5 })
    expect(correlationText(flat)).toBe('no variation')
  })

  it("says a server's number of too few shared days is none, whatever it is", () => {
    expect(correlationText({ value: 1, n: 2 })).toBe('too few shared days')
    expect(correlationText({ value: 1, n: MIN_SHARED_DAYS })).toBe('1.00')
  })

  it('writes a number to two places', () => {
    expect(correlationText({ value: 0.123456, n: 9 })).toBe('0.12')
  })
})
