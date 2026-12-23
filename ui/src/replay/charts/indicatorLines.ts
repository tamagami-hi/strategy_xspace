import { type Candle, type LineAt, candleEnd } from './candles'
import { type DaySeries, reachedBy } from './daySeries'
import { type Advanced, type Stream, createRun } from './indicatorRun'
import { type Stepper, bollingerStepper, emaStepper, ladderStepper, rsiStepper } from './indicators'
import type { MinuteRead } from './minuteVwap'

export const INDICATORS = [
  ['ema9', 'EMA 9'],
  ['ema21', 'EMA 21'],
  ['vwap', 'VWAP'],
  ['bollinger', 'Bollinger 20, 2'],
  ['rsi', 'RSI 14'],
  ['ladder', 'Fibonacci ladder'],
] as const

export type IndicatorKey = (typeof INDICATORS)[number][0]

export const SLOTS: Record<IndicatorKey, number> = { ema9: 1, ema21: 2, vwap: 3, bollinger: 4, rsi: 5, ladder: 6 }
export const VWAP_TITLE = 'VWAP'
export const LADDER_TITLE = 'Fibonacci ladder'
export const LADDER_LENGTHS = [8, 13, 21, 34, 55, 89] as const
export const CURVE_LADDER_NOTE = 'Fibonacci ladder: EMAs of 8, 13, 21, 34, 55 and 89 points of this curve, and a line on the longest one known.'
export const LADDER_NOTE = 'Fibonacci ladder: EMAs of 8, 13, 21, 34, 55 and 89 bars of this timeframe, and a line on the longest one known, times the factor set below.'
export const LADDER_FACTOR = 1
const LADDER_EMA = 'Ladder EMA '

const SHORT = 9
const LONG = 21
const BAND_LENGTH = 20
const BAND_WIDTH = 2
const RSI_LENGTH = 14

export interface IndicatorLine {
  title: string
  slot: number
  pane: 0 | 1
  points: readonly LineAt[]
}

export interface Sources {
  closes: Stream<number | null>
  vwap: Stream<number | null> | null
  waiting?: boolean
}

interface Line {
  titles: readonly string[]
  pane: 0 | 1
  advance: (sources: Sources) => Advanced | null
}

export function ladderShade(title: string, shades: readonly string[]): string | null {
  const at = LADDER_LENGTHS.findIndex((length) => title === ladderEmaTitle(length))
  return at < 0 ? null : (shades[shades.length - LADDER_LENGTHS.length + at] ?? null)
}

export function ladderEmaTitle(length: number) {
  return `${LADDER_EMA}${length}`
}

export function isLadderEma(title: string) {
  return title.startsWith(LADDER_EMA)
}

export function isLadderFactor(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value) && value > 0
}

export function isIndicator(value: unknown): value is IndicatorKey {
  return INDICATORS.some(([key]) => key === value)
}

export function closesOf(candles: readonly Candle[], series: DaySeries | undefined, width: number, position: number): Stream<number | null> {
  if (width > 1 || series === undefined) {
    return { basis: [candles[0]], count: candles.length, tsAt: (at) => candles[at].start, sampleAt: (at) => candles[at].close }
  }
  return { basis: [series], count: reachedBy(series.ts, position), tsAt: (at) => series.ts[at], sampleAt: (at) => series.value[at] }
}

export function stampedOf(candles: readonly Candle[], minutes: MinuteRead, volumes: unknown, width: number, position: number): Stream<number | null> {
  return {
    basis: [candles[0], volumes, width],
    count: candles.length,
    tsAt: (at) => candles[at].start,
    sampleAt: (at) => minutes.vwapBy(Math.min(candleEnd(candles[at], width), position)),
  }
}

export function servedOf(candles: readonly Candle[], served: DaySeries, width: number, position: number): Stream<number | null> {
  return {
    basis: [candles[0], served, width],
    count: candles.length,
    tsAt: (at) => candles[at].start,
    sampleAt: (at) => served.value[reachedBy(served.ts, Math.min(candleEnd(candles[at], width), position)) - 1] ?? null,
  }
}

function single(value: number | null) {
  return [value]
}

function closesLine<S, V>(titles: readonly string[], pane: 0 | 1, stepper: Stepper<S, number | null, V>, parts: (value: V | null) => readonly (number | null)[]): Line {
  const run = createRun(stepper, parts, titles.length)
  return { titles, pane, advance: ({ closes }) => run.advance(closes) }
}

const LADDER_UNKNOWN: readonly null[] = [...LADDER_LENGTHS, LADDER_TITLE].map(() => null)

const PASSED: Stepper<null, number | null, number> = { start: null, step: (state, value) => ({ state, value }) }

function vwapLine(): Line {
  let passed = createRun(PASSED, single, 1)
  let emptied = false
  return {
    titles: [VWAP_TITLE],
    pane: 0,
    advance: ({ vwap, waiting }) => {
      if (vwap !== null) {
        emptied = false
        return passed.advance(vwap)
      }
      if (waiting !== true) {
        return null
      }
      const restarted = !emptied
      emptied = true
      passed = createRun(PASSED, single, 1)
      return { points: [[]], restarted }
    },
  }
}

const LINES: Record<IndicatorKey, (factor: number) => Line> = {
  ema9: () => closesLine(['EMA 9'], 0, emaStepper(SHORT), single),
  ema21: () => closesLine(['EMA 21'], 0, emaStepper(LONG), single),
  vwap: vwapLine,
  bollinger: () =>
    closesLine(['BB mid', 'BB upper', 'BB lower'], 0, bollingerStepper(BAND_LENGTH, BAND_WIDTH), (band) => [
      band?.mid ?? null,
      band?.upper ?? null,
      band?.lower ?? null,
    ]),
  rsi: () => closesLine(['RSI 14'], 1, rsiStepper(RSI_LENGTH), single),
  ladder: (factor) =>
    closesLine([...LADDER_LENGTHS.map(ladderEmaTitle), LADDER_TITLE], 0, ladderStepper(LADDER_LENGTHS, factor), (values) => values ?? LADDER_UNKNOWN),
}

export function createIndicatorBook() {
  let held = new Map<IndicatorKey, Line>()
  let generation = 0
  let ladderAt = LADDER_FACTOR

  function read(chosen: readonly IndicatorKey[], sources: Sources, ladderFactor = LADDER_FACTOR) {
    const kept = new Map<IndicatorKey, Line>()
    let restarted = false
    if (ladderFactor !== ladderAt) {
      held.delete('ladder')
      ladderAt = ladderFactor
    }
    const lines = INDICATORS.flatMap(([key]): IndicatorLine[] => {
      if (!chosen.includes(key)) {
        return []
      }
      const line = held.get(key) ?? LINES[key](ladderFactor)
      kept.set(key, line)
      const advanced = line.advance(sources)
      if (advanced === null) {
        return []
      }
      restarted ||= advanced.restarted
      return line.titles.map((title, part) => ({ title, slot: SLOTS[key], pane: line.pane, points: advanced.points[part] }))
    })
    held = kept
    generation += restarted ? 1 : 0
    return { lines, restarted, generation }
  }

  return { read }
}
