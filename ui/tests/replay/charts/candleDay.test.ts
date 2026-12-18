import { describe, expect, it } from 'vitest'
import { type Candle, NOTHING_DRAWN } from '../../../src/replay/charts/candles'
import { advanceCandles, paneWidth, widthOff } from '../../../src/replay/charts/candleDay'
import { daySeries } from '../../../src/replay/charts/daySeries'
import { SECOND, T0, at } from '../fixtures'

const MINUTE = 60
const NINE_FIFTEEN = T0

function minutes(count: number, more: { volume?: (number | null)[] } = {}) {
  const closes = Array.from({ length: count }, (_, minute) => (minute + 1) * MINUTE)
  return daySeries({
    from_ts: T0,
    after: closes,
    value: closes.map((_, minute) => 2_500_000 + minute * 100),
    open: closes.map((_, minute) => 2_499_950 + minute * 100),
    high: closes.map((_, minute) => 2_500_400 + minute * 100),
    low: closes.map((_, minute) => 2_499_500 + minute * 100),
    volume: more.volume ?? closes.map((_, minute) => 1_000 + minute),
    oi: closes.map(() => null),
    symbol: 'NSE:NIFTY50-INDEX',
    source: 'candles',
    step_seconds: MINUTE,
  })
}

function bars(candles: readonly Candle[]) {
  return candles.map(({ start, open, high, low, close, seconds, volume }) => [(start - T0) / SECOND, open, high, low, close, seconds, volume])
}

function upTo(second: number, width = MINUTE, day = minutes(6)) {
  return advanceCandles(day, width, NINE_FIFTEEN, NOTHING_DRAWN, at(second)).changed
}

describe("a candle day's series", () => {
  it('keeps each candle at its close, with its open, high, low and volume, in rupees', () => {
    const day = minutes(2)
    expect(day.ts).toEqual([at(60), at(120)])
    expect(day.value).toEqual([25_000, 25_001])
    expect(day.open).toEqual([24_999.5, 25_000.5])
    expect(day.high).toEqual([25_004, 25_005])
    expect(day.low).toEqual([24_995, 24_996])
    expect(day.volume).toEqual([1_000, 1_001])
    expect(day.step).toBe(MINUTE)
  })
})

describe('one-minute bars on a candle day', () => {
  it("are the answer's own candles, each at its minute's start", () => {
    expect(bars(upTo(120))).toEqual([
      [0, 24_999.5, 25_004, 24_995, 25_000, 60, 1_000],
      [60, 25_000.5, 25_005, 24_996, 25_001, 60, 1_001],
    ])
  })

  it('show no candle before its close, and the 09:15 one at 09:16:00', () => {
    expect(upTo(59)).toEqual([])
    expect(bars(upTo(60))).toEqual([[0, 24_999.5, 25_004, 24_995, 25_000, 60, 1_000]])
    expect(upTo(119)).toHaveLength(1)
  })

  it('leave a minute whose close is unknown out, never carrying the one before', () => {
    const day = minutes(3)
    const missing = { ...day, value: [day.value[0], null, day.value[2]] }
    expect(bars(advanceCandles(missing, MINUTE, NINE_FIFTEEN, NOTHING_DRAWN, at(180)).changed).map(([start]) => start)).toEqual([0, 120])
  })
})

describe("a candle day's straddle", () => {
  function straddle() {
    return daySeries({
      from_ts: T0,
      after: [MINUTE, 2 * MINUTE],
      value: [11_200, 18_000],
      open: [11_000, null],
      high: [11_400, null],
      low: [10_800, null],
      strike: [2_415_000, 2_415_000],
      source: 'candles',
      step_seconds: MINUTE,
    })
  }

  it('draws each minute as a candle from its own open, high, low and close, its high above its low', () => {
    const [candle] = bars(advanceCandles(straddle(), MINUTE, NINE_FIFTEEN, NOTHING_DRAWN, at(60)).changed)
    expect(candle).toEqual([0, 110, 114, 108, 112, 60, undefined])
    expect(candle[2]).toBeGreaterThan(candle[3] as number)
  })

  it('draws a minute whose bar is unknown at its close alone', () => {
    const drawn = bars(advanceCandles(straddle(), MINUTE, NINE_FIFTEEN, NOTHING_DRAWN, at(120)).changed)
    expect(drawn[1]).toEqual([60, 180, 180, 180, 180, 60, undefined])
  })
})

describe('wider bars on a candle day', () => {
  it('merge their minutes: the first open, the highest high, the lowest low, the last close and the volumes summed', () => {
    expect(bars(upTo(360, 300))).toEqual([
      [0, 24_999.5, 25_008, 24_995, 25_004, 300, 5_010],
      [300, 25_004.5, 25_009, 25_000, 25_005, 60, 1_005],
    ])
  })

  it('grow minute by minute as each closes', () => {
    expect(bars(upTo(120, 180))).toEqual([[0, 24_999.5, 25_005, 24_995, 25_001, 120, 2_001]])
  })

  it('know no volume when one of their minutes has none', () => {
    const day = minutes(3, { volume: [1_000, null, 1_002] })
    expect(bars(advanceCandles(day, 180, NINE_FIFTEEN, NOTHING_DRAWN, at(180)).changed)[0][6]).toBeNull()
  })
})

describe("a candle day's widths", () => {
  it('turns the second widths off and draws nothing finer than a minute', () => {
    expect(widthOff(1, MINUTE)).toMatch(/one-minute candles/)
    expect(widthOff(15, MINUTE)).toMatch(/one-minute candles/)
    expect(widthOff(60, MINUTE)).toBeNull()
    expect(widthOff(15, 1)).toBeNull()
    expect(paneWidth(5, MINUTE)).toBe(MINUTE)
    expect(paneWidth(300, MINUTE)).toBe(300)
    expect(paneWidth(5, 1)).toBe(5)
  })
})
