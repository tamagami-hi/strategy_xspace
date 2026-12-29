import type { LiveChain, LiveQuote } from '../../api/types/live'
import { counted } from '../../format/counts'
import { strikeText } from '../../format/strike'
import { istSeconds } from '../../format/time'
import { dayText } from '../lines/words'

const SECOND_MS = 1_000
const MINUTE_S = 60
export const OF_NOW_MS = 5 * SECOND_MS
const VIX_PARTS = 100
const VIX = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
const LACKS = { not_traded_today: 'not traded today', no_price_yet: 'no price yet' } as const

export const NO_LIVE_PRICES = 'No live price of an option has come yet.'
export const LIVE_CHAIN = 'Option chain of the market now'
export const OLD_PRICES = 'A time below a price: nothing was heard of that option since.'
export const FROM_THE_FILE = "These prices come from the recorder's file, which does not say how old each of them is."

export function standText({ ts, index_paise: index, vix_x100: vix }: LiveChain) {
  if (ts === null) {
    return null
  }
  const stands = index === null ? 'the index is unknown' : `the index stands at ${strikeText(index)}`
  const fear = vix === null ? '' : ` and India VIX at ${VIX.format(vix / VIX_PARTS)}`
  return `At ${istSeconds(ts)} ${stands}${fear}.`
}

export function stoppedText({ now_ts: now, ts }: LiveChain) {
  if (ts === null || now - ts <= OF_NOW_MS) {
    return null
  }
  const seconds = Math.round((now - ts) / SECOND_MS)
  const age = seconds < 2 * MINUTE_S ? counted(seconds, 'seconds') : counted(Math.floor(seconds / MINUTE_S), 'minutes')
  return `The prices stopped at ${istSeconds(ts)}, ${age} ago. What stands below is of then.`
}

export function followedText({ strikes, expiry }: LiveChain) {
  const [first, last] = [strikes.at(0), strikes.at(-1)]
  if (first === undefined || last === undefined || expiry === null) {
    return null
  }
  return `Followed: ${counted(strikes.length, 'strikes')} from ${strikeText(first.strike_paise)} to ${strikeText(last.strike_paise)}, of the nearest expiry, ${dayText(expiry)}.`
}

export function heardText({ heard_ts: heard }: LiveQuote, ts: number | null) {
  return heard === null || ts === null || ts - heard <= OF_NOW_MS ? null : istSeconds(heard)
}

export function lackText({ missing }: LiveQuote) {
  return missing === null ? null : LACKS[missing]
}

export function hasOldPrices({ strikes, ts }: LiveChain) {
  return strikes.some(({ ce, pe }) => [ce, pe].some((quote) => quote !== null && heardText(quote, ts) !== null))
}
