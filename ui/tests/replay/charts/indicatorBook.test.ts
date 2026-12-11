import { describe, expect, it } from 'vitest'
import { type Candle, type Drawn, type LineAt, NOTHING_DRAWN, advance, candleEnd } from '../../../src/replay/charts/candles'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { type IndicatorKey, type IndicatorLine, closesOf, createIndicatorBook, stampedOf } from '../../../src/replay/charts/indicatorLines'
import { bollinger, ema, rsi } from '../../../src/replay/charts/indicators'
import { type VolumeSeries, createMinuteTally } from '../../../src/replay/charts/minuteVwap'

const SECOND = 1_000
const ORIGIN = Date.UTC(2026, 10, 26, 3, 45)
const ALL: readonly IndicatorKey[] = ['ema9', 'ema21', 'vwap', 'bollinger', 'rsi', 'ladder']
const CLOSES_ONLY: readonly IndicatorKey[] = ['ema9', 'ema21', 'bollinger', 'rsi', 'ladder']
const RUNGS = [8, 13, 21, 34, 55, 89]
const UNKNOWN = new Set([40, 41, 95])
const QUIET_FROM = 150
const QUIET_TO = 170
const LAST = 400

function at(seconds: number) {
  return ORIGIN + seconds * SECOND
}

function day(shift = 0): DaySeries {
  const seconds = Array.from({ length: LAST + 4 }, (_, step) => step - 3).filter((each) => each < QUIET_FROM || each > QUIET_TO)
  return {
    ts: seconds.map(at),
    value: seconds.map((each) => (UNKNOWN.has(each) ? null : 200 + shift + Math.round(Math.sin(each / 7) * 500) / 100 + each / 50)),
    strike: null,
  }
}

const VOLUME: VolumeSeries = (() => {
  const seconds = Array.from({ length: LAST + 4 }, (_, step) => step - 3)
  return { ts: seconds.map(at), volume: seconds.map((each) => 1_000 + each * 75 + (each % 4) * 10) }
})()

function paneOf(series: DaySeries, width: number) {
  let drawn: Drawn = NOTHING_DRAWN
  let candles: Candle[] = []
  return (to: number) => {
    const fresh = to < drawn.to
    const grown = advance(series, width, ORIGIN, fresh ? NOTHING_DRAWN : drawn, to)
    const held = fresh ? [] : candles
    const first = grown.changed.at(0)
    const kept = first !== undefined && held.at(-1)?.start === first.start ? held.slice(0, -1) : held
    candles = [...kept, ...grown.changed]
    drawn = grown.drawn
    return candles
  }
}

function along(ts: readonly number[], values: readonly (number | null)[]): LineAt[] {
  return ts.map((each, index) => ({ ts: each, value: values[index] ?? null }))
}

function minuteVwapOf(series: DaySeries, candles: readonly Candle[], width: number, to: number) {
  const minutes = createMinuteTally().read(series, VOLUME, ORIGIN, to)
  return candles.map((candle) => minutes.vwapBy(Math.min(candleEnd(candle, width), to)))
}

function whole(series: DaySeries, candles: readonly Candle[], width: number, to: number, chosen = ALL) {
  const until = series.ts.filter((ts) => ts <= to).length
  const ts = width > 1 ? candles.map((candle) => candle.start) : series.ts.slice(0, until)
  const close = width > 1 ? candles.map((candle) => candle.close) : series.value.slice(0, until)
  const bands = bollinger(close, 20, 2)
  const vwap = minuteVwapOf(series, candles, width, to)
  const rungs = RUNGS.map((length) => ema(close, length))
  const longest = close.map((_, index) => rungs.map((line) => line[index]).findLast((value) => value !== null) ?? null)
  const lines: Record<IndicatorKey, Record<string, LineAt[]>> = {
    ema9: { 'EMA 9': along(ts, ema(close, 9)) },
    ema21: { 'EMA 21': along(ts, ema(close, 21)) },
    vwap: { VWAP: along(candles.map((candle) => candle.start), vwap) },
    bollinger: {
      'BB mid': along(ts, bands.map((band) => band?.mid ?? null)),
      'BB upper': along(ts, bands.map((band) => band?.upper ?? null)),
      'BB lower': along(ts, bands.map((band) => band?.lower ?? null)),
    },
    rsi: { 'RSI 14': along(ts, rsi(close, 14)) },
    ladder: {
      ...Object.fromEntries(RUNGS.map((length, rung) => [`Ladder EMA ${length}`, along(ts, rungs[rung])])),
      'Fibonacci ladder': along(ts, longest),
    },
  }
  return Object.assign({}, ...chosen.map((key) => lines[key]))
}

function shown(lines: readonly IndicatorLine[]) {
  return Object.fromEntries(lines.map((line) => [line.title, [...line.points]]))
}

function reader() {
  const book = createIndicatorBook()
  const tally = createMinuteTally()
  return (series: DaySeries, candles: readonly Candle[], width: number, to: number, chosen = ALL) =>
    book.read(chosen, {
      closes: closesOf(candles, series, width, to),
      vwap: chosen.includes('vwap') ? stampedOf(candles, tally.read(series, VOLUME, ORIGIN, to), VOLUME, width, to) : null,
    })
}

function counting<T extends object>(target: T, count: () => void): T {
  return new Proxy(target, {
    get(held, key, receiver) {
      if (typeof key === 'string' && /^\d+$/.test(key)) {
        count()
      }
      return Reflect.get(held, key, receiver)
    },
  })
}

describe("a pane's indicator book, stepped forward with the replay clock", () => {
  it.each([1, 5, 60])('gives every line the values a whole-day compute gives, at each tick, %i-second bars', (width) => {
    const series = day()
    const pane = paneOf(series, width)
    const read = reader()
    for (let seconds = -2; seconds <= LAST; seconds += 1) {
      const candles = pane(at(seconds))
      expect(shown(read(series, candles, width, at(seconds)).lines)).toEqual(whole(series, candles, width, at(seconds)))
    }
  })

  it.each([1, 60])('keeps up when the clock jumps forward unevenly, %i-second bars', (width) => {
    const series = day()
    const pane = paneOf(series, width)
    const read = reader()
    for (const seconds of [-1, 0, 2, 39, 42, 96, 149, 171, 230, 231, 399]) {
      const candles = pane(at(seconds))
      expect(shown(read(series, candles, width, at(seconds)).lines)).toEqual(whole(series, candles, width, at(seconds)))
    }
  })

  it('reads only the samples after the last settled one', () => {
    let reads = 0
    const plain = day()
    const series = { ...plain, ts: counting(plain.ts, () => (reads += 1)), value: counting(plain.value, () => (reads += 1)) }
    const pane = paneOf(plain, 1)
    const read = reader()
    read(series, pane(at(200)), 1, at(200))
    const candles = counting(pane(at(203)), () => (reads += 1))
    reads = 0
    read(series, candles, 1, at(203))
    expect(reads).toBeLessThanOrEqual(80)
  })

  it('carries on while the clock moves forward, and starts again on a seek back', () => {
    const series = day()
    const pane = paneOf(series, 60)
    const read = reader()
    read(series, pane(at(300)), 60, at(300))
    expect(read(series, pane(at(301)), 60, at(301)).restarted).toBe(false)
    const back = pane(at(130))
    const seeked = read(series, back, 60, at(130))
    expect(seeked.restarted).toBe(true)
    expect(shown(seeked.lines)).toEqual(whole(series, back, 60, at(130)))
  })

  it('keeps a restart in its generation when it is read again before the lines are drawn', () => {
    const series = day()
    const pane = paneOf(series, 60)
    const read = reader()
    const drawnAt = read(series, pane(at(300)), 60, at(300)).generation
    expect(read(series, pane(at(301)), 60, at(301)).generation).toBe(drawnAt)
    const back = pane(at(130))
    const discarded = read(series, back, 60, at(130))
    const again = read(series, back, 60, at(130))
    expect(discarded.restarted).toBe(true)
    expect(again.restarted).toBe(false)
    expect(again.generation).not.toBe(drawnAt)
    expect(again.generation).toBe(discarded.generation)
  })

  it('starts again after a timeframe change, also while the candles are still the old timeframe', () => {
    const series = day()
    const read = reader()
    const minutes = paneOf(series, 60)(at(300))
    read(series, minutes, 60, at(300))
    read(series, minutes, 1, at(300))
    const seconds = paneOf(series, 1)(at(300))
    const changed = read(series, seconds, 1, at(300))
    expect(changed.restarted).toBe(true)
    expect(shown(changed.lines)).toEqual(whole(series, seconds, 1, at(300)))
  })

  it('starts again on another source, and draws a line ticked again from the start', () => {
    const first = day()
    const second = day(3)
    const read = reader()
    read(first, paneOf(first, 1)(at(250)), 1, at(250))
    const candles = paneOf(second, 1)(at(250))
    const other = read(second, candles, 1, at(250), CLOSES_ONLY)
    expect(other.restarted).toBe(true)
    expect(shown(other.lines)).toEqual(whole(second, candles, 1, at(250), CLOSES_ONLY))
    const again = read(second, candles, 1, at(250))
    expect(again.restarted).toBe(true)
    expect(shown(again.lines)).toEqual(whole(second, candles, 1, at(250)))
  })
})
