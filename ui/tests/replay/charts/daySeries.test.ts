import { describe, expect, it } from 'vitest'
import type { SeriesRow } from '../../../src/api/types/replay'
import { daySeries, reachedBy, securitySeries } from '../../../src/replay/charts/daySeries'
import { SECOND, T0, at } from '../fixtures'

describe('daySeries', () => {
  it("puts each value on its own second and reads hundredths, keeping an unknown one unknown and a zero a zero", () => {
    const day = daySeries({ from_ts: T0, after: [0, 1, 2, 41], value: [2_500_050, null, 0, 2_500_100] })
    expect(day.ts).toEqual([at(0), at(1), at(2), at(41)])
    expect(day.value).toEqual([25_000.5, null, 0, 25_001])
    expect(day.strike).toBeNull()
  })

  it('keeps the strikes an ATM straddle followed, in paise', () => {
    const day = daySeries({ from_ts: T0, after: [0, 1], value: [1, 2], strike: [2_500_000, null] })
    expect(day.strike).toEqual([2_500_000, null])
  })
})

describe('two frames of one second', () => {
  it('leave the later one, so no second is drawn twice', () => {
    const day = daySeries({ from_ts: T0, after: [0, 1, 1, 2], value: [100, 200, 300, 400], strike: [1, 2, 3, 4] })
    expect(day.ts).toEqual([at(0), at(1), at(2)])
    expect(day.value).toEqual([1, 3, 4])
    expect(day.strike).toEqual([1, 3, 4])
    const rows: SeriesRow[] = [{ ts: T0 + 10, ltp: 100 }, { ts: T0 + 990, ltp: 200 }]
    expect(securitySeries({ rows, gaps: [] }, 'ltp')).toEqual({ ts: [at(0)], value: [2], strike: null })
  })
})

describe('securitySeries', () => {
  it('reads the asked field on whole seconds, an absent or null field unknown', () => {
    const rows: SeriesRow[] = [
      { ts: T0 + 437, ltp: 10_025, bid: 1 },
      { ts: at(1) + 12, ltp: null },
      { ts: at(2), bid: 2 },
    ]
    const day = securitySeries({ rows, gaps: [] }, 'ltp')
    expect(day.ts).toEqual([at(0), at(1), at(2)])
    expect(day.value).toEqual([100.25, null, null])
  })
})

describe('reachedBy', () => {
  const ts = [0, 1, 2, 44].map(at)

  it.each([
    [-1, 0],
    [0, 1],
    [2, 3],
    [43, 3],
    [44, 4],
    [100, 4],
  ])('counts the seconds up to %i as %i', (second, count) => {
    expect(reachedBy(ts, T0 + second * SECOND)).toBe(count)
  })

  it('counts none of an empty day', () => {
    expect(reachedBy([], T0)).toBe(0)
  })
})
