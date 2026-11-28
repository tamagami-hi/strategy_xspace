import type { SeriesReply } from '../../api/types/replay'
import type { DaySeries } from './daySeries'

const SECOND_MS = 1000
const MINUTE_MS = 60_000
const FIELD = 'volume'
const SESSION_OPENS = 'T09:15:00+05:30'

export interface VolumeSeries {
  ts: readonly number[]
  volume: readonly (number | null)[]
}

interface Reading {
  ts: number
  price: number | null
  volume: number | null
}

interface Stamp {
  end: number
  vwap: number | null
}

export interface MinuteRead {
  vwapBy: (ts: number) => number | null
}

interface Forming {
  start: number
  price: number
}

interface Weighed {
  open: number
  forming: Forming | null
  latest: number | null
  mark: number | null
  weighted: number
  weight: number
}

interface Stepped {
  state: Weighed
  done: Stamp | null
}

function lastOfEachSecond(seconds: readonly number[]) {
  return seconds.flatMap((second, at) => (seconds[at + 1] === second ? [] : [at]))
}

export function marketVolumes({ rows }: SeriesReply): VolumeSeries {
  const seconds = rows.map((row) => Math.floor(row.ts / SECOND_MS) * SECOND_MS)
  const kept = lastOfEachSecond(seconds)
  return { ts: kept.map((at) => seconds[at]), volume: kept.map((at) => rows[at][FIELD] ?? null) }
}

export function sessionOpen(date: string): number {
  return Date.parse(`${date}${SESSION_OPENS}`)
}

function minuteOf(ts: number) {
  return ts - (ts % MINUTE_MS)
}

function opened(open: number): Weighed {
  return { open, forming: null, latest: null, mark: null, weighted: 0, weight: 0 }
}

function traded({ latest, mark }: Weighed) {
  return latest === null || mark === null ? 0 : Math.max(0, latest - mark)
}

function reach(state: Weighed, ts: number): Stepped {
  const { forming } = state
  if (forming === null || minuteOf(ts) <= forming.start) {
    return { state, done: null }
  }
  const moved = traded(state)
  const weighed = moved > 0 ? { weighted: state.weighted + forming.price * moved, weight: state.weight + moved } : {}
  const next = { ...state, ...weighed, forming: null, mark: state.latest }
  return { state: next, done: { end: forming.start + MINUTE_MS, vwap: next.weight > 0 ? next.weighted / next.weight : null } }
}

function read(state: Weighed, { ts, price, volume }: Reading): Stepped {
  if (ts < state.open) {
    return { state, done: null }
  }
  const reached = reach(state, ts)
  const latest = volume ?? reached.state.latest
  const forming = price === null ? reached.state.forming : { start: minuteOf(ts), price }
  return { state: { ...reached.state, latest, forming }, done: reached.done }
}

function stampBy(stamps: readonly Stamp[], ts: number): number | null {
  let low = 0
  let high = stamps.length
  while (low < high) {
    const middle = (low + high) >> 1
    if (stamps[middle].end <= ts) {
      low = middle + 1
    } else {
      high = middle
    }
  }
  return low === 0 ? null : stamps[low - 1].vwap
}

interface Cursor {
  price: number
  volume: number
}

function nextReading(prices: DaySeries, volumes: VolumeSeries, at: Cursor, clock: number): { reading: Reading; at: Cursor } | null {
  const priceTs = at.price < prices.ts.length && prices.ts[at.price] <= clock ? prices.ts[at.price] : Number.POSITIVE_INFINITY
  const volumeTs = at.volume < volumes.ts.length && volumes.ts[at.volume] <= clock ? volumes.ts[at.volume] : Number.POSITIVE_INFINITY
  const ts = Math.min(priceTs, volumeTs)
  if (ts === Number.POSITIVE_INFINITY) {
    return null
  }
  const [isPriced, isCounted] = [priceTs === ts, volumeTs === ts]
  return {
    reading: { ts, price: isPriced ? prices.value[at.price] : null, volume: isCounted ? volumes.volume[at.volume] : null },
    at: { price: at.price + (isPriced ? 1 : 0), volume: at.volume + (isCounted ? 1 : 0) },
  }
}

export function createMinuteTally() {
  let basis: readonly unknown[] = []
  let at: Cursor = { price: 0, volume: 0 }
  let to = Number.NEGATIVE_INFINITY
  let state = opened(0)
  let stamps: Stamp[] = []

  function stepped(next: Stepped) {
    state = next.state
    if (next.done !== null) {
      stamps = [...stamps, next.done]
    }
  }

  function readTo(prices: DaySeries, volumes: VolumeSeries, open: number, clock: number): MinuteRead {
    const asked = [prices, volumes, open]
    if (clock < to || asked.some((each, place) => each !== basis[place])) {
      basis = asked
      at = { price: 0, volume: 0 }
      state = opened(open)
      stamps = []
    }
    for (let next = nextReading(prices, volumes, at, clock); next !== null; next = nextReading(prices, volumes, at, clock)) {
      at = next.at
      stepped(read(state, next.reading))
    }
    if (clock >= open) {
      stepped(reach(state, clock))
    }
    to = clock
    const held = stamps
    return { vwapBy: (ts) => stampBy(held, ts) }
  }

  return { read: readTo }
}
