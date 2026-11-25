import { describe, expect, it } from 'vitest'
import {
  type Candle,
  NOTHING_DRAWN,
  advance,
  candleEnd,
  candleStart,
  isGapped,
  originOf,
  seconds,
  spaced,
} from '../../../src/replay/charts/candles'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { SECOND, T0, at } from '../fixtures'

const MINUTE = 60
const NINE_FIFTEEN = T0

function series(points: [second: number, value: number | null][]): DaySeries {
  return { ts: points.map(([second]) => at(second)), value: points.map(([, value]) => value), strike: null }
}

function everySecond(count: number) {
  return series(Array.from({ length: count }, (_, second) => [second, 25_000 + second] as [number, number]))
}

function upTo(day: DaySeries, second: number, width = MINUTE) {
  return advance(day, width, NINE_FIFTEEN, NOTHING_DRAWN, at(second))
}

function bars(candles: readonly Candle[]) {
  return candles.map(({ start, open, high, low, close, seconds: held }) => [(start - T0) / SECOND, open, high, low, close, held])
}

describe("a bar's seconds (BAR-3)", () => {
  it('starts the day at its quarter of an hour, whichever second was captured first', () => {
    expect(originOf(T0)).toBe(T0)
    expect(originOf(T0 + 3 * SECOND)).toBe(T0)
    expect(originOf(T0 + 899 * SECOND)).toBe(T0)
    expect(originOf(T0 + 900 * SECOND)).toBe(T0 + 900 * SECOND)
  })

  it('holds s+1 to s+60, so 09:16:00 is the last second of the 09:15 bar and 09:16:01 the first of the 09:16 one', () => {
    expect(candleStart(at(1), NINE_FIFTEEN, MINUTE)).toBe(at(0))
    expect(candleStart(at(60), NINE_FIFTEEN, MINUTE)).toBe(at(0))
    expect(candleStart(at(61), NINE_FIFTEEN, MINUTE)).toBe(at(60))
    expect(candleStart(at(120), NINE_FIFTEEN, MINUTE)).toBe(at(60))
  })

  it.each([
    [5, 6, 5],
    [15, 15, 0],
    [180, 181, 180],
    [300, 300, 0],
    [900, 901, 900],
  ])('keeps the rule at %i seconds wide', (width, second, start) => {
    expect(candleStart(at(second), NINE_FIFTEEN, width)).toBe(at(start))
  })

  it('is a second by itself at one second wide', () => {
    expect(candleStart(at(0), NINE_FIFTEEN, 1)).toBe(at(0))
    expect(candleStart(at(61), NINE_FIFTEEN, 1)).toBe(at(61))
  })

  it('ends on its last second', () => {
    const [bar] = upTo(everySecond(61), 60).changed
    expect(candleEnd(bar, MINUTE)).toBe(at(60))
    const [first] = upTo(everySecond(1), 0, 1).changed
    expect(candleEnd(first, 1)).toBe(at(0))
  })

  it("leaves the frame at the day's origin out of every bar, but not out of the seconds", () => {
    expect(upTo(everySecond(1), 0).changed).toEqual([])
    expect(bars(upTo(everySecond(2), 1).changed)).toEqual([[0, 25_001, 25_001, 25_001, 25_001, 1]])
    expect(bars(upTo(everySecond(2), 1, 1).changed)).toEqual([
      [0, 25_000, 25_000, 25_000, 25_000, 1],
      [1, 25_001, 25_001, 25_001, 25_001, 1],
    ])
  })
})

describe('advance', () => {
  it('opens, raises, lowers and closes a bar from the seconds it holds', () => {
    const day = series([[1, 100], [2, 104], [3, 97], [4, 101], [61, 102], [62, 99]])
    expect(bars(upTo(day, 62).changed)).toEqual([
      [0, 100, 104, 97, 101, 4],
      [60, 102, 102, 99, 99, 2],
    ])
  })

  it('never uses a second past the one it goes to', () => {
    const day = series([[1, 100], [2, 101], [3, 900]])
    expect(bars(upTo(day, 2).changed)).toEqual([[0, 100, 101, 100, 101, 2]])
    expect(upTo(day, 0).changed).toEqual([])
  })

  it('grows the forming bar from where it stood, and says only what changed', () => {
    const day = everySecond(200)
    const first = upTo(day, 90)
    expect(bars(first.changed)).toEqual([
      [0, 25_001, 25_060, 25_001, 25_060, 60],
      [60, 25_061, 25_090, 25_061, 25_090, 30],
    ])
    const next = advance(day, MINUTE, NINE_FIFTEEN, first.drawn, at(91))
    expect(bars(next.changed)).toEqual([[60, 25_061, 25_091, 25_061, 25_091, 31]])
    const later = advance(day, MINUTE, NINE_FIFTEEN, next.drawn, at(122))
    expect(bars(later.changed)).toEqual([
      [60, 25_061, 25_120, 25_061, 25_120, 60],
      [120, 25_121, 25_122, 25_121, 25_122, 2],
    ])
  })

  it('comes to the same bars however its way there was cut up', () => {
    const day = everySecond(400)
    const whole = upTo(day, 377).changed
    const steps = [1, 59, 60, 61, 119, 120, 240, 377]
    const held = steps.reduce(
      ({ drawn, found }, to) => {
        const step = advance(day, MINUTE, NINE_FIFTEEN, drawn, at(to))
        const starts = new Map([...found, ...step.changed.map((candle) => [candle.start, candle] as const)])
        return { drawn: step.drawn, found: starts }
      },
      { drawn: NOTHING_DRAWN, found: new Map<number, Candle>() },
    )
    expect([...held.found.values()]).toEqual(whole)
  })

  it('changes nothing when it goes nowhere', () => {
    const day = everySecond(100)
    const first = upTo(day, 90)
    expect(advance(day, MINUTE, NINE_FIFTEEN, first.drawn, at(90)).changed).toEqual([])
  })

  it('passes over an unknown value and never takes it for zero', () => {
    const day = series([[1, 100], [2, null], [3, 102]])
    expect(bars(upTo(day, 3).changed)).toEqual([[0, 100, 102, 100, 102, 2]])
    expect(upTo(series([[1, null], [2, null]]), 2).changed).toEqual([])
  })

  it('keeps a zero that was captured', () => {
    expect(bars(upTo(series([[1, 0]]), 1).changed)).toEqual([[0, 0, 0, 0, 0, 1]])
  })

  it('draws no bar over a minute with no second, and none is made up for it', () => {
    const day = series([[1, 100], [181, 103]])
    expect(bars(upTo(day, 181).changed)).toEqual([
      [0, 100, 100, 100, 100, 1],
      [180, 103, 103, 103, 103, 1],
    ])
  })
})

describe('isGapped', () => {
  const whole = upTo(everySecond(61), 60).changed[0]
  const short = upTo(series([[1, 100], [2, 101], [60, 102]]), 60).changed[0]

  it('names a closed bar that misses seconds, and no closed bar that has them all', () => {
    expect(isGapped(short, MINUTE, at(60))).toBe(true)
    expect(isGapped(whole, MINUTE, at(60))).toBe(false)
  })

  it('names no bar that is still forming', () => {
    expect(isGapped(short, MINUTE, at(59))).toBe(false)
    expect(isGapped(upTo(everySecond(31), 30).changed[0], MINUTE, at(30))).toBe(false)
  })

  it('counts a second whose value is unknown as missing', () => {
    const unknown = series(Array.from({ length: 61 }, (_, second) => [second, second === 30 ? null : 100] as [number, number | null]))
    expect(isGapped(upTo(unknown, 60).changed[0], MINUTE, at(60))).toBe(true)
  })

  it('names no bar of one second', () => {
    expect(isGapped(upTo(everySecond(2), 1, 1).changed[0], 1, at(1))).toBe(false)
  })
})

describe('spaced', () => {
  const held = (second: number) => ({ start: at(second), open: 1, high: 1, low: 1, close: 1, seconds: 60 })

  it('keeps the place of each bar with nothing known between two that are', () => {
    expect(spaced([held(0), held(180), held(240)], null, MINUTE)).toEqual([
      { start: at(0), candle: held(0) },
      { start: at(60), candle: null },
      { start: at(120), candle: null },
      { start: at(180), candle: held(180) },
      { start: at(240), candle: held(240) },
    ])
  })

  it('goes on from the last bar drawn, the same bar again leaving no place', () => {
    expect(spaced([held(60), held(180)], at(60), MINUTE)).toEqual([
      { start: at(60), candle: held(60) },
      { start: at(120), candle: null },
      { start: at(180), candle: held(180) },
    ])
    expect(spaced([], at(60), MINUTE)).toEqual([])
  })
})

describe('seconds', () => {
  const day = series([[0, 100], [1, 101], [2, null], [3, 103], [44, 104], [45, 105]])

  it('keeps every second reached, an unknown one absent, and none past the one it goes to', () => {
    expect(seconds(day, NOTHING_DRAWN, at(3)).points).toEqual([
      { ts: at(0), value: 100 },
      { ts: at(1), value: 101 },
      { ts: at(2), value: null },
      { ts: at(3), value: 103 },
    ])
  })

  it('keeps the place of every missing second, absent', () => {
    const start = seconds(day, NOTHING_DRAWN, at(3))
    const { points } = seconds(day, start.drawn, at(45))
    expect(points.slice(0, 40)).toEqual(Array.from({ length: 40 }, (_, each) => ({ ts: at(4 + each), value: null })))
    expect(points.slice(40)).toEqual([
      { ts: at(44), value: 104 },
      { ts: at(45), value: 105 },
    ])
  })

  it('goes on from where it stood', () => {
    const start = seconds(day, NOTHING_DRAWN, at(1))
    expect(seconds(day, start.drawn, at(1)).points).toEqual([])
    expect(seconds(day, start.drawn, at(2)).points).toEqual([{ ts: at(2), value: null }])
  })
})
