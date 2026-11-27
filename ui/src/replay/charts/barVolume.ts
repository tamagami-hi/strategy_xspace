import { type Candle, candleEnd, candleStart } from './candles'
import { vwap } from './indicators'

export interface VolumeSeries {
  ts: readonly number[]
  volume: readonly (number | null)[]
  strike?: readonly (number | null)[]
}

export type VolumeAt = (start: number) => number | null

export interface BarVolumes {
  volumeAt: VolumeAt
  rolledAt: (start: number) => boolean
}

type Strike = number | null | undefined

interface Forming {
  start: number
  base: number | null
  last: number | null
  known: number | null
  fell: boolean
  rolled: boolean
}

interface Bucketing {
  base: number | null
  strike: Strike
  forming: Forming | undefined
}

interface Bucketed {
  state: Bucketing
  closed: Forming | undefined
}

const UNBUCKETED: Bucketing = { base: null, strike: undefined, forming: undefined }

function volumeOf({ base, last, fell }: Forming) {
  return base === null || last === null || fell || last < base ? null : last - base
}

function grown(bar: Forming, volume: number | null): Forming {
  if (volume === null) {
    return { ...bar, last: null }
  }
  return { ...bar, last: volume, known: volume, fell: bar.fell || (bar.known !== null && volume < bar.known) }
}

function baseOf({ base, forming }: Bucketing, rolled: boolean, volume: number | null) {
  if (rolled) {
    return volume
  }
  return forming === undefined ? base : forming.last
}

function bucketed(state: Bucketing, ts: number, volume: number | null, strike: Strike, origin: number, width: number): Bucketed {
  if (ts <= origin) {
    return { state: { ...state, base: volume, strike }, closed: undefined }
  }
  const rolled = state.strike !== undefined && strike !== state.strike
  const start = candleStart(ts, origin, width)
  const { forming } = state
  if (forming !== undefined && forming.start === start) {
    const kept = rolled ? { ...forming, base: volume, known: volume, fell: false, rolled } : forming
    return { state: { ...state, strike, forming: grown(kept, volume) }, closed: undefined }
  }
  const base = baseOf(state, rolled, volume)
  return { state: { base, strike, forming: grown({ start, base, last: null, known: base, fell: false, rolled }, volume) }, closed: forming }
}

export function bucketVolumes(series: VolumeSeries, origin: number, width: number, to: number): Map<number, number | null> {
  const volumes = new Map<number, number | null>()
  let state = UNBUCKETED
  for (let at = 0; at < series.ts.length && series.ts[at] <= to; at += 1) {
    const next = bucketed(state, series.ts[at], series.volume[at], series.strike?.[at], origin, width)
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
  let closed = new Map<number, Forming>()

  function read(series: VolumeSeries, origin: number, width: number, clock: number): BarVolumes {
    const asked = [series, origin, width]
    if (clock < to || asked.some((each, at) => each !== basis[at])) {
      basis = asked
      next = 0
      state = UNBUCKETED
      closed = new Map()
    }
    for (; next < series.ts.length && series.ts[next] <= clock; next += 1) {
      const stepped = bucketed(state, series.ts[next], series.volume[next], series.strike?.[next], origin, width)
      if (stepped.closed !== undefined) {
        closed.set(stepped.closed.start, stepped.closed)
      }
      state = stepped.state
    }
    to = clock
    const { forming } = state
    const known = closed
    const barOf = (start: number) => (forming !== undefined && forming.start === start ? forming : known.get(start))
    return {
      volumeAt: (start) => {
        const bar = barOf(start)
        return bar === undefined ? null : volumeOf(bar)
      },
      rolledAt: (start) => barOf(start)?.rolled ?? false,
    }
  }

  return { read }
}

export function sessionVwap(candles: readonly Candle[], volumeAt: VolumeAt, origin: number, width: number): (number | null)[] {
  const inSession = candles.filter((candle) => candleEnd(candle, width) > origin)
  const values = vwap(inSession.map(({ start, high, low, close }) => ({ high, low, close, volume: volumeAt(start) })))
  const before = candles.length - inSession.length
  return [...candles.slice(0, before).map(() => null), ...values]
}
