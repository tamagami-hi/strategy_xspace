import { type Candle, candleEnd, candleStart } from './candles'
import { vwap } from './indicators'

export interface VolumeSeries {
  ts: readonly number[]
  volume: readonly (number | null)[]
}

interface Forming {
  start: number
  base: number | null
  last: number | null
  known: number | null
  fell: boolean
}

function volumeOf({ base, last, fell }: Forming) {
  return base === null || last === null || fell || last < base ? null : last - base
}

function grown(bar: Forming, volume: number | null): Forming {
  if (volume === null) {
    return { ...bar, last: null }
  }
  return { ...bar, last: volume, known: volume, fell: bar.fell || (bar.known !== null && volume < bar.known) }
}

export function bucketVolumes(series: VolumeSeries, origin: number, width: number, to: number): Map<number, number | null> {
  const volumes = new Map<number, number | null>()
  const close = (bar: Forming) => {
    volumes.set(bar.start, volumeOf(bar))
    return bar.last
  }
  let base: number | null = null
  let forming: Forming | undefined
  for (let at = 0; at < series.ts.length; at += 1) {
    const ts = series.ts[at]
    const volume = series.volume[at]
    if (ts > to) {
      break
    }
    if (ts <= origin) {
      base = volume
      continue
    }
    const start = candleStart(ts, origin, width)
    if (forming === undefined || forming.start !== start) {
      base = forming === undefined ? base : close(forming)
      forming = { start, base, last: null, known: base, fell: false }
    }
    forming = grown(forming, volume)
  }
  if (forming !== undefined) {
    close(forming)
  }
  return volumes
}

export function sessionVwap(
  candles: readonly Candle[],
  volumes: ReadonlyMap<number, number | null>,
  origin: number,
  width: number,
): (number | null)[] {
  const inSession = candles.filter((candle) => candleEnd(candle, width) > origin)
  const values = vwap(inSession.map(({ start, high, low, close }) => ({ high, low, close, volume: volumes.get(start) ?? null })))
  const before = candles.length - inSession.length
  return [...candles.slice(0, before).map(() => null), ...values]
}
