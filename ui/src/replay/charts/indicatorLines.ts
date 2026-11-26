import type { Candle, LineAt } from './candles'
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

function along(candles: readonly Candle[], values: readonly (number | null)[]): LineAt[] {
  return candles.map((candle, at) => ({ ts: candle.start, value: values[at] ?? null }))
}

function linesOf(key: IndicatorKey, candles: readonly Candle[], closes: readonly number[], vwap: readonly (number | null)[] | null): IndicatorLine[] {
  const slot = SLOTS[key]
  switch (key) {
    case 'ema9':
      return [{ title: 'EMA 9', slot, pane: 0, points: along(candles, ema(closes, SHORT)) }]
    case 'ema21':
      return [{ title: 'EMA 21', slot, pane: 0, points: along(candles, ema(closes, LONG)) }]
    case 'vwap':
      return vwap === null ? [] : [{ title: 'VWAP', slot, pane: 0, points: along(candles, vwap) }]
    case 'rsi':
      return [{ title: 'RSI 14', slot, pane: 1, points: along(candles, rsi(closes, RSI_LENGTH)) }]
    case 'bollinger': {
      const bands = bollinger(closes, BAND_LENGTH, BAND_WIDTH)
      return (['mid', 'upper', 'lower'] as const).map((part) => ({
        title: `BB ${part}`,
        slot,
        pane: 0,
        points: along(
          candles,
          bands.map((band) => band?.[part] ?? null),
        ),
      }))
    }
  }
}

export function indicatorLines(
  candles: readonly Candle[],
  chosen: readonly IndicatorKey[],
  vwap: readonly (number | null)[] | null,
): IndicatorLine[] {
  const closes = candles.map((candle) => candle.close)
  return INDICATORS.flatMap(([key]) => (chosen.includes(key) ? linesOf(key, candles, closes, vwap) : []))
}
