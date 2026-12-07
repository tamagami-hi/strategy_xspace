import { IST_SHIFT_S } from '../../charts/chartTime'
import { type Candle, type LineAt, candleEnd } from './candles'
import { type DaySeries, reachedBy } from './daySeries'
import type { LegendVwap, Reading } from './Legend'
import type { Pointed } from './paneChart'
import type { ShownVwap } from './usePaneIndicators'

const SECOND_MS = 1000

export function grownBy(candles: Candle[], changed: readonly Candle[]) {
  const first = changed.at(0)
  const kept = first !== undefined && candles.at(-1)?.start === first.start ? candles.slice(0, -1) : candles
  return [...kept, ...changed]
}

function strikeAt(series: DaySeries, ts: number) {
  return series.strike?.[reachedBy(series.ts, ts) - 1] ?? null
}

function valueAt(points: readonly LineAt[], ts: number) {
  let low = 0
  let high = points.length
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (points[middle].ts < ts) {
      low = middle + 1
    } else {
      high = middle
    }
  }
  return points[low]?.ts === ts ? points[low].value : undefined
}

export function legendVwapOf(vwap: ShownVwap | null, reading: Reading | null, colour: string): LegendVwap | undefined {
  if (vwap === null || (reading === null && vwap.failed === null)) {
    return undefined
  }
  const value = reading === null ? undefined : valueAt(vwap.points, reading.candle.start)
  const titled = vwap.title === undefined ? {} : { title: vwap.title }
  return { value, colour, failed: vwap.failed, ...titled }
}

export function readingOf(
  candles: readonly Candle[],
  series: DaySeries | undefined,
  width: number,
  position: number,
  pointed: Pointed | null,
): Reading | null {
  const start = pointed === null ? null : (pointed.time - IST_SHIFT_S) * SECOND_MS
  const found = start === null ? -1 : candles.findLastIndex((candle) => candle.start <= start)
  const at = found === -1 ? candles.length - 1 : found
  const candle = candles.at(at)
  if (candle === undefined || series === undefined) {
    return null
  }
  return {
    candle,
    before: at > 0 ? candles[at - 1].close : null,
    strike: strikeAt(series, Math.min(candleEnd(candle, width), position)),
  }
}
