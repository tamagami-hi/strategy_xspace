import type { LiveChain, LiveQuote } from '../../api/types/live'
import { istDate } from '../../format/time'
import { merged } from '../../replay/charts/candleDay'
import { type Candle, candleStart } from '../../replay/charts/candles'
import type { ChartSource } from '../../replay/charts/source'
import type { DayClock } from './dayClock'

const SECOND_MS = 1_000
const MINUTE_MS = 60_000
const MINUTE_S = 60
const HUNDREDTHS = 100
const FOLLOWED: readonly ChartSource['kind'][] = ['spot', 'vix', 'atm_straddle', 'straddle', 'ce', 'pe']

export interface Finished {
  ts: number
  strike: number | null
}

export interface Forming {
  minute: number
  heard: number
  strike: number | null
  candle: Candle
}

export type Grow = (held: readonly Forming[], finished: Finished) => readonly Forming[]

export interface FollowedDay {
  source: ChartSource
  date: string
  expiry: string | null
  opens: number
  closes: number
}

export const NOTHING_HEARD: readonly Forming[] = []

export function followsTheMarket(source: ChartSource) {
  return FOLLOWED.includes(source.kind)
}

function minuteOf(ts: number) {
  return Math.ceil(ts / MINUTE_MS) * MINUTE_MS
}

function isSameStrike({ strike }: Forming, finished: Finished) {
  return finished.strike === null || strike === finished.strike
}

export function stillForming(held: readonly Forming[], finished: Finished) {
  return held.filter((each) => each.minute > finished.ts && isSameStrike(each, finished))
}

function priceOf(chain: LiveChain, { source, expiry }: FollowedDay, finished: Finished, minute: number): number | null {
  if (source.kind === 'spot') {
    return chain.index_paise
  }
  if (source.kind === 'vix') {
    return chain.vix_x100
  }
  const strike = 'strike' in source ? source.strike : finished.strike
  const row = chain.expiry === expiry ? chain.strikes.find((each) => each.strike_paise === strike) : undefined
  const inTheMinute = (quote: LiveQuote | null = null) => {
    const heard = quote?.heard_ts ?? null
    return quote === null || (heard !== null && minuteOf(heard + SECOND_MS) < minute) ? null : quote.price_paise
  }
  const [ce, pe] = [inTheMinute(row?.ce), inTheMinute(row?.pe)]
  if (source.kind === 'ce' || source.kind === 'pe') {
    return source.kind === 'ce' ? ce : pe
  }
  return ce === null || pe === null ? null : ce + pe
}

function grown(running: Forming | undefined, { minute, heard, strike }: Omit<Forming, 'candle'>, value: number): Forming {
  const { open, high, low } = running?.candle ?? { open: value, high: value, low: value }
  const candle = { start: minute - MINUTE_MS, open, high: Math.max(high, value), low: Math.min(low, value), close: value, seconds: MINUTE_S }
  return { minute, heard, strike, candle }
}

export function grownBy(chain: LiveChain, day: FollowedDay): Grow {
  return (held, finished) => {
    const { ts, now_ts: now } = chain
    if (!followsTheMarket(day.source) || ts === null || now - ts > MINUTE_MS || istDate(ts) !== day.date) {
      return NOTHING_HEARD
    }
    const minute = minuteOf(ts)
    const still = stillForming(held, finished)
    const ended = still.filter((each) => each.minute < minute)
    if (minute <= finished.ts || ts <= day.opens || minute > day.closes) {
      return ended
    }
    const paise = priceOf(chain, day, finished, minute)
    const running = still.find((each) => each.minute === minute)
    return paise === null ? ended : [...ended, grown(running, { minute, heard: ts, strike: finished.strike }, paise / HUNDREDTHS)]
  }
}

export function barsOfNow(forming: readonly Forming[], last: Candle | null, { origin, width }: Pick<DayClock, 'origin' | 'width'>): Candle[] {
  const bars: Candle[] = []
  for (const { minute, candle } of forming) {
    const start = candleStart(minute, origin, width)
    const own = bars.at(-1)
    const before = own ?? last
    const bar = before?.start === start ? merged(before, candle) : { ...candle, start }
    if (own?.start === start) {
      bars[bars.length - 1] = bar
    } else {
      bars.push(bar)
    }
  }
  return bars
}
