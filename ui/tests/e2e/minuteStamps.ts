import type { APIRequestContext } from '@playwright/test'
import { type ReplaySeriesReply, daySeries } from '../../src/replay/charts/daySeries'
import { read } from './fixtureApp'

const MINUTE_MS = 60_000

export interface LegReading {
  ts: number
  ltp: number | null
  volume: number | null
}

export interface Priced {
  strike: number
  price: number
}

export type Legs = Map<string, readonly LegReading[]>

export const keyOf = (strike: number, side: 'ce' | 'pe') => `${strike} ${side}`

interface MarketRows {
  rows: { ts: number; ltp?: number | null; volume?: number | null }[]
}

export async function legOf(request: APIRequestContext, id: string, date: string, side: 'ce' | 'pe', strike: number): Promise<LegReading[]> {
  const named = daySeries(await read<ReplaySeriesReply>(request, `/api/v1/replays/${id}/series?of=${side}&strike_paise=${strike}`))
  const market = await read<MarketRows>(request, `/api/v1/market/series?security_id=${named.security}&date=${date}&fields=ltp,volume`)
  return market.rows.map((row) => ({ ts: Math.floor(row.ts / 1000) * 1000, ltp: row.ltp || null, volume: row.volume ?? null }))
}

function latestBefore(readings: readonly LegReading[], end: number) {
  const before = readings.filter((each) => each.ts < end && each.volume !== null)
  return before.at(-1)?.volume ?? null
}

function traded(now: number | null, before: number | null | undefined) {
  return now === null || before === null || before === undefined ? 0 : Math.max(0, now - before)
}

export function spikesStamps(priced: ReadonlyMap<number, Priced>, legs: Legs, sides: readonly ('ce' | 'pe')[]) {
  let weighted = 0
  let weight = 0
  let marks = new Map<string, number | null>()
  const stamps: { end: number; vwap: number | null }[] = []
  for (const [start, { strike, price }] of [...priced].sort(([a], [b]) => a - b)) {
    const end = start + MINUTE_MS
    const snapshot = new Map([...legs].map(([key, readings]) => [key, latestBefore(readings, end)]))
    const moved = Math.min(...sides.map((side) => traded(snapshot.get(keyOf(strike, side)) ?? null, marks.get(keyOf(strike, side)))))
    weighted += price * moved
    weight += moved
    marks = snapshot
    stamps.push({ end, vwap: weight > 0 ? weighted / weight : null })
  }
  return stamps
}

export function stampAt(stamps: readonly { end: number; vwap: number | null }[], ts: number) {
  return stamps.filter((stamp) => stamp.end <= ts).at(-1)?.vwap ?? null
}

export function minutesOf(readings: readonly { ts: number; strike: number | null; price: number | null }[]) {
  const priced = new Map<number, Priced>()
  for (const { ts, strike, price } of readings) {
    if (strike !== null && price !== null) {
      priced.set(ts - (ts % MINUTE_MS), { strike, price })
    }
  }
  return priced
}
