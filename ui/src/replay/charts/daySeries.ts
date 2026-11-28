import type { SeriesReply } from '../../api/types/replay'

const SECOND_MS = 1000
const HUNDREDTHS = 100
const LAST_OF_A_SECOND_MS = SECOND_MS - 1

export interface DaySeries {
  ts: readonly number[]
  value: readonly (number | null)[]
  strike: readonly (number | null)[] | null
  security?: number
}

export interface ReplaySeriesReply {
  from_ts: number
  after: number[]
  value: (number | null)[]
  strike?: (number | null)[]
  security_id?: number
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

export function daySeries(reply: ReplaySeriesReply): DaySeries {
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
