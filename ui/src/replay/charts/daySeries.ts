import type { SeriesReply } from '../../api/types/replay'

const SECOND_MS = 1000
const HUNDREDTHS = 100
const LAST_OF_A_SECOND_MS = SECOND_MS - 1

type Values = readonly (number | null)[]

export interface DaySeries {
  ts: readonly number[]
  value: Values
  strike: Values | null
  security?: number
  open?: Values
  high?: Values
  low?: Values
  volume?: Values
  step?: number
}

export interface ReplaySeriesReply {
  from_ts: number
  after: number[]
  value: (number | null)[]
  strike?: (number | null)[]
  security_id?: number
  open?: (number | null)[]
  high?: (number | null)[]
  low?: (number | null)[]
  volume?: (number | null)[]
  oi?: (number | null)[]
  symbol?: string | null
  source?: 'candles'
  step_seconds?: number
}

function hundredth(value: number | null) {
  return value === null ? null : value / HUNDREDTHS
}

function lastOfEachSecond({ ts, value, strike }: DaySeries): DaySeries {
  const kept = ts.flatMap((each, at) => (ts[at + 1] === each ? [] : [at]))
  return kept.length === ts.length
    ? { ts, value, strike }
    : { ts: kept.map((at) => ts[at]), value: kept.map((at) => value[at]), strike: strike && kept.map((at) => strike[at]) }
}

function candleSeries(reply: ReplaySeriesReply, step: number): DaySeries {
  const { open, high, low, volume } = reply
  return {
    ts: reply.after.map((after) => reply.from_ts + after * SECOND_MS),
    value: reply.value.map(hundredth),
    strike: reply.strike ?? null,
    step,
    ...(open && { open: open.map(hundredth) }),
    ...(high && { high: high.map(hundredth) }),
    ...(low && { low: low.map(hundredth) }),
    ...(volume && { volume }),
  }
}

export function daySeries(reply: ReplaySeriesReply): DaySeries {
  if (reply.step_seconds !== undefined) {
    return candleSeries(reply, reply.step_seconds)
  }
  const series = lastOfEachSecond({
    ts: reply.after.map((after) => reply.from_ts + after * SECOND_MS),
    value: reply.value.map(hundredth),
    strike: reply.strike ?? null,
  })
  return reply.security_id === undefined ? series : { ...series, security: reply.security_id }
}

export function securitySeries(reply: SeriesReply, field: string): DaySeries {
  return lastOfEachSecond({
    ts: reply.rows.map((row) => Math.floor(row.ts / SECOND_MS) * SECOND_MS),
    value: reply.rows.map((row) => hundredth(row[field] ?? null)),
    strike: null,
  })
}

export interface DayReach {
  fromTs: number
  toTs: number
}

export function dayReach({ first_ts, last_ts }: { first_ts: number; last_ts: number }): DayReach {
  return { fromTs: first_ts, toTs: last_ts + LAST_OF_A_SECOND_MS }
}

export function reachedBy(ts: readonly number[], to: number) {
  let low = 0
  let high = ts.length
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (ts[middle] <= to) {
      low = middle + 1
    } else {
      high = middle
    }
  }
  return low
}
