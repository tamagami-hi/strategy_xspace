import { describe, expect, it } from 'vitest'
import { barVwap } from '../../../src/replay/charts/barVwap'
import type { DaySeries } from '../../../src/replay/charts/daySeries'

const MINUTE_MS = 60_000

function bars(value: (number | null)[], volume: (number | null)[]): DaySeries {
  return { ts: value.map((_, at) => (at + 1) * MINUTE_MS), value, strike: null, volume, step: 60 }
}

describe("a candle day's VWAP from its minute bars", () => {
  it('weighs each close by its own minute volume after the first minute with a close, worked by hand', () => {
    const line = barVwap(bars([10_000, 10_100, 10_200], [1_000, 1_001, 1_002]))
    expect(line.ts).toEqual([MINUTE_MS, 2 * MINUTE_MS, 3 * MINUTE_MS])
    expect(line.value[0]).toBeNull()
    expect(line.value[1]).toBe(10_100)
    expect(line.value[2]).toBeCloseTo((10_100 * 1_001 + 10_200 * 1_002) / 2_003, 9)
  })

  it('gives the first minute with a close no weight, as the per-second line does, not the first minute', () => {
    const line = barVwap(bars([null, 10_100, 10_200, 10_300], [700, 1_001, 1_002, 0]))
    expect(line.value).toEqual([null, null, 10_200, 10_200])
  })

  it('stays unknown until a minute weighs something, and a minute of no weight or no close leaves it as it was', () => {
    const line = barVwap(bars([10_000, 10_100, 10_200, null, 10_400], [0, null, 500, 900, 0]))
    expect(line.value).toEqual([null, null, 10_200, 10_200, 10_200])
  })

  it('keeps the series it was worked from unchanged', () => {
    const series = bars([10_000], [5])
    barVwap(series)
    expect(series.value).toEqual([10_000])
  })
})
