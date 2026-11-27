import { describe, expect, it } from 'vitest'
import { bucketVolumes, sessionVwap } from '../../../src/replay/charts/barVolume'
import type { Candle } from '../../../src/replay/charts/candles'

const SECOND = 1_000
const MINUTE = 60 * SECOND
const ORIGIN = Date.UTC(2026, 10, 25, 3, 45)

function at(seconds: number) {
  return ORIGIN + seconds * SECOND
}

function series(samples: readonly [seconds: number, cumulative: number | null][]) {
  return { ts: samples.map(([seconds]) => at(seconds)), volume: samples.map(([, cumulative]) => cumulative) }
}

function lookup(volumes: ReadonlyMap<number, number | null>) {
  return (start: number) => volumes.get(start) ?? null
}

function candle(start: number, close: number): Candle {
  return { start, open: close, high: close, low: close, close, seconds: 1 }
}

describe("a chart bar's volume, as derived bars take it (BAR-3)", () => {
  it('is the change in cumulative volume over its seconds, from the last one at or before the session start', () => {
    const volumes = bucketVolumes(series([[-5, 100], [0, 150], [1, 160], [60, 220], [61, 230], [120, 250]]), ORIGIN, 60, at(120))
    expect([...volumes]).toEqual([
      [ORIGIN, 70],
      [ORIGIN + MINUTE, 30],
    ])
  })

  it('is unknown where the cumulative volume falls or the bar ends unknown, and so is the next bar', () => {
    const fell = bucketVolumes(series([[0, 100], [1, 120], [2, 110], [61, 130]]), ORIGIN, 60, at(61))
    expect(fell.get(ORIGIN)).toBeNull()
    expect(fell.get(ORIGIN + MINUTE)).toBe(20)
    const lost = bucketVolumes(series([[0, 100], [1, 120], [2, null], [61, 130]]), ORIGIN, 60, at(61))
    expect(lost.get(ORIGIN)).toBeNull()
    expect(lost.get(ORIGIN + MINUTE)).toBeNull()
  })

  it('is read only to the replay time, so the forming bar weighs no volume traded after it', () => {
    const volumes = bucketVolumes(series([[0, 100], [30, 200], [59, 300], [60, 400], [61, 450]]), ORIGIN, 60, at(30))
    expect([...volumes]).toEqual([[ORIGIN, 100]])
  })

  it('keys a one-second bar by its own second, as the chart draws it', () => {
    const volumes = bucketVolumes(series([[0, 100], [1, 130], [2, 135]]), ORIGIN, 1, at(2))
    expect([...volumes]).toEqual([
      [at(1), 30],
      [at(2), 5],
    ])
  })
})

describe("a chart's VWAP over its bars", () => {
  it('weighs each bar of the session by its volume and leaves the second before the session out', () => {
    const volumes = bucketVolumes(series([[0, 100], [1, 130], [2, 140]]), ORIGIN, 1, at(2))
    const candles = [candle(at(0), 50), candle(at(1), 60), candle(at(2), 70)]
    expect(sessionVwap(candles, lookup(volumes), ORIGIN, 1)).toEqual([null, 60, (60 * 30 + 70 * 10) / 40])
  })

  it("counts a bar chart's first bar, which opens at the session start", () => {
    const candles = [candle(ORIGIN, 50), candle(ORIGIN + MINUTE, 60)]
    const volumes = new Map([
      [ORIGIN, 10],
      [ORIGIN + MINUTE, 30],
    ])
    expect(sessionVwap(candles, lookup(volumes), ORIGIN, 60)).toEqual([50, (50 * 10 + 60 * 30) / 40])
  })

  it('is unknown for a bar of the session with no volume read, and after it', () => {
    const candles = [candle(at(1), 60), candle(at(2), 70)]
    expect(sessionVwap(candles, lookup(new Map([[at(1), 10]])), ORIGIN, 1)).toEqual([60, null])
  })
})
