import { type Candle, candleEnd, candleStart } from './candles'
import { vwap } from './indicators'

export interface VolumeSeries {
  ts: readonly number[]
  volume: readonly (number | null)[]
}

export type VolumeAt = (start: number) => number | null

interface Forming {
  start: number
  base: number | null
  last: number | null
  known: number | null
  fell: boolean
}

interface Bucketing {
  base: number | null
  forming: Forming | undefined
}

interface Bucketed {
  state: Bucketing
  closed: Forming | undefined
}

const UNBUCKETED: Bucketing = { base: null, forming: undefined }

function volumeOf({ base, last, fell }: Forming) {
  return base === null || last === null || fell || last < base ? null : last - base
}

function grown(bar: Forming, volume: number | null): Forming {
  if (volume === null) {
    return { ...bar, last: null }
  }
  return { ...bar, last: volume, known: volume, fell: bar.fell || (bar.known !== null && volume < bar.known) }
}

function bucketed(state: Bucketing, ts: number, volume: number | null, origin: number, width: number): Bucketed {
  if (ts <= origin) {
    return { state: { ...state, base: volume }, closed: undefined }
  }
  const start = candleStart(ts, origin, width)
  const { forming } = state
  if (forming !== undefined && forming.start === start) {
    return { state: { ...state, forming: grown(forming, volume) }, closed: undefined }
  }
  const base = forming === undefined ? state.base : forming.last
  return { state: { base, forming: grown({ start, base, last: null, known: base, fell: false }, volume) }, closed: forming }
}

export function bucketVolumes(series: VolumeSeries, origin: number, width: number, to: number): Map<number, number | null> {
  const volumes = new Map<number, number | null>()
  let state = UNBUCKETED
  for (let at = 0; at < series.ts.length && series.ts[at] <= to; at += 1) {
    const next = bucketed(state, series.ts[at], series.volume[at], origin, width)
    if (next.closed !== undefined) {
      volumes.set(next.closed.start, volumeOf(next.closed))
    }
    state = next.state
  }
  if (state.forming !== undefined) {
    volumes.set(state.forming.start, volumeOf(state.forming))
  }
  return volumes
}

export function createVolumeTally() {
  let basis: readonly unknown[] = []
  let next = 0
  let to = Number.NEGATIVE_INFINITY
  let state = UNBUCKETED
  let closed = new Map<number, number | null>()

  function read(series: VolumeSeries, origin: number, width: number, clock: number): VolumeAt {
    const asked = [series, origin, width]
    if (clock < to || asked.some((each, at) => each !== basis[at])) {
      basis = asked
      next = 0
      state = UNBUCKETED
      closed = new Map()
    }
    for (; next < series.ts.length && series.ts[next] <= clock; next += 1) {
      const stepped = bucketed(state, series.ts[next], series.volume[next], origin, width)
      if (stepped.closed !== undefined) {
        closed.set(stepped.closed.start, volumeOf(stepped.closed))
      }
      state = stepped.state
    }
    to = clock
    const { forming } = state
    const known = closed
    return (start) => (forming !== undefined && forming.start === start ? volumeOf(forming) : (known.get(start) ?? null))
  }

  return { read }
}

export function sessionVwap(candles: readonly Candle[], volumeAt: VolumeAt, origin: number, width: number): (number | null)[] {
  const inSession = candles.filter((candle) => candleEnd(candle, width) > origin)
  const values = vwap(inSession.map(({ start, high, low, close }) => ({ high, low, close, volume: volumeAt(start) })))
  const before = candles.length - inSession.length
  return [...candles.slice(0, before).map(() => null), ...values]
}
