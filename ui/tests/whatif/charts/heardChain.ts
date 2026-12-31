import type { LiveChain, LiveQuote } from '../../../src/api/types/live'
import { closeOf } from '../madePicture'

const SECOND = 1_000

export const LISTED = [2_500_000, 2_505_000] as const
export const EXPIRY = '2026-08-13'

export function secondOf(minute: number, second: number) {
  return closeOf(minute - 1) + second * SECOND
}

export function quoteAt(ts: number, paise: number | null, more: Partial<LiveQuote> = {}): LiveQuote {
  return { price_paise: paise, heard_ts: paise === null ? null : ts - SECOND, missing: paise === null ? 'not_traded_today' : null, ...more }
}

export function chainOf(ts: number, index: number, more: Partial<LiveChain> = {}): LiveChain {
  return {
    underlying: 'NIFTY',
    now_ts: ts + SECOND,
    ts,
    from: 'line',
    expiry: EXPIRY,
    index_paise: index,
    vix_x100: 1_250,
    at_the_money_paise: LISTED[0],
    strikes: LISTED.map((strike, at) => ({ strike_paise: strike, ce: quoteAt(ts, 9_000 + 100 * at), pe: quoteAt(ts, 7_000 + 200 * at) })),
    ...more,
  }
}
