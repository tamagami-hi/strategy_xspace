import type { Candle, LineAt } from './candles'
import { type DaySeries, reachedBy } from './daySeries'
import { bollinger, ema, rsi } from './indicators'

export const INDICATORS = [
  ['ema9', 'EMA 9'],
  ['ema21', 'EMA 21'],
  ['vwap', 'VWAP'],
  ['bollinger', 'Bollinger 20, 2'],
  ['rsi', 'RSI 14'],
] as const

export type IndicatorKey = (typeof INDICATORS)[number][0]

export const SLOTS: Record<IndicatorKey, number> = { ema9: 1, ema21: 2, vwap: 3, bollinger: 4, rsi: 5 }

const SHORT = 9
const LONG = 21
const BAND_LENGTH = 20
const BAND_WIDTH = 2
const RSI_LENGTH = 14

export interface IndicatorLine {
  title: string
  slot: number
  pane: 0 | 1
  points: LineAt[]
}

export function isIndicator(value: unknown): value is IndicatorKey {
  return INDICATORS.some(([key]) => key === value)
}

export interface Closes {
  ts: readonly number[]
  close: readonly (number | null)[]
}

export function closesOf(candles: readonly Candle[], series: DaySeries | undefined, width: number, position: number): Closes {
  if (width > 1 || series === undefined) {
    return { ts: candles.map((candle) => candle.start), close: candles.map((candle) => candle.close) }
  }
  const until = reachedBy(series.ts, position)
  return { ts: series.ts.slice(0, until), close: series.value.slice(0, until) }
}

function along(ts: readonly number[], values: readonly (number | null)[]): LineAt[] {
  return ts.map((each, at) => ({ ts: each, value: values[at] ?? null }))
}

function linesOf(key: IndicatorKey, candles: readonly Candle[], closes: Closes, vwap: readonly (number | null)[] | null): IndicatorLine[] {
  const slot = SLOTS[key]
  switch (key) {
    case 'ema9':
      return [{ title: 'EMA 9', slot, pane: 0, points: along(closes.ts, ema(closes.close, SHORT)) }]
    case 'ema21':
      return [{ title: 'EMA 21', slot, pane: 0, points: along(closes.ts, ema(closes.close, LONG)) }]
    case 'vwap':
      return vwap === null ? [] : [{ title: 'VWAP', slot, pane: 0, points: along(candles.map((candle) => candle.start), vwap) }]
    case 'rsi':
      return [{ title: 'RSI 14', slot, pane: 1, points: along(closes.ts, rsi(closes.close, RSI_LENGTH)) }]
    case 'bollinger': {
      const bands = bollinger(closes.close, BAND_LENGTH, BAND_WIDTH)
      return (['mid', 'upper', 'lower'] as const).map((part) => ({
        title: `BB ${part}`,
        slot,
        pane: 0,
        points: along(
          closes.ts,
          bands.map((band) => band?.[part] ?? null),
        ),
      }))
    }
  }
}

export function indicatorLines(
  candles: readonly Candle[],
  closes: Closes,
  chosen: readonly IndicatorKey[],
  vwap: readonly (number | null)[] | null,
): IndicatorLine[] {
  return INDICATORS.flatMap(([key]) => (chosen.includes(key) ? linesOf(key, candles, closes, vwap) : []))
}
