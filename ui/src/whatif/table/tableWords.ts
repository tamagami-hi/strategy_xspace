import type { NeededLevel, TableAnswer, WorthRow } from '../../api/types/whatifTable'
import type { WhatIfReason } from '../../api/types/whatif'
import { istTime } from '../../format/time'
import { UNKNOWN } from '../../format/unknown'
import { reasonWords } from '../reasonWords'
import type { Shows, Wrong } from './cards'

const PAISE = 100
const PERCENT = 100
const HOUR = 60
const WHOLE_FROM = 20
const TONES = [0.05, 0.3, 0.6] as const
const MINUS = '−'
const DAY = new Intl.DateTimeFormat('en-GB', { timeZone: 'Asia/Kolkata', day: 'numeric', month: 'short' })
const WHOLE = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 0 })
const TO_THE_PAISA = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
const TO_A_TENTH = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 1 })
const ASKS_FOR_A_PRICE = 'Our rule was measured up to 3% away from the market and up to 135 minutes ahead. Type what the option costs there too, and the table counts from that price.'
const REFUSED: Partial<Record<WhatIfReason, string>> = {
  out_of_reach: ASKS_FOR_A_PRICE,
  not_measured_so_far_ahead: ASKS_FOR_A_PRICE,
  less_than_it_pays_at_once: 'With the index there the option pays at least that much at once, so no volatility fits. Type a higher price.',
  no_volatility_fits: 'No volatility gives this price. Check the index, the price and the time.',
  part_of_the_settlement_is_known: 'In the last half hour of an expiry day part of the settlement is known, so no other time can be typed.',
  too_late: 'So late the table does not reach. Choose an earlier minute.',
}

export const NOT_TOLD = '?'
export const NOT_JUDGED: WhatIfReason = 'level_not_judged_yet'

export function ruleText(underlying: string) {
  return `What an option is worth if ${underlying} stands there at that time. By our price rule, not how likely it is. "Now" counts the move as made in a quarter of an hour.`
}

export function wrongText(wrong: Wrong, underlying: string) {
  return {
    index: `Enter where ${underlying} stands.`,
    price: 'Enter what the option costs, from 0.05 on.',
    at: 'Enter a time from 9:16 to 15:29.',
    wanted: 'Enter the price you want to see, from 0.05 on.',
    percent: 'Enter a volatility from 1 to 500 percent.',
  }[wrong]
}

export function levelText(paise: number) {
  return WHOLE.format(paise / PAISE)
}

export function pointsText(paise: number | null) {
  if (paise === null) {
    return UNKNOWN
  }
  const points = paise / PAISE
  return (Math.abs(points) < WHOLE_FROM ? TO_A_TENTH : WHOLE).format(points)
}

export function signedText(value: number, text: (value: number) => string) {
  const told = text(Math.abs(value))
  return /[1-9]/.test(told) ? `${value < 0 ? MINUS : '+'}${told}` : told
}

export function exactText(paise: number | null) {
  return paise === null ? UNKNOWN : TO_THE_PAISA.format(paise / PAISE)
}

export function ivText(iv: number | null) {
  return iv === null ? UNKNOWN : `${(iv * PERCENT).toFixed(1)}%`
}

export function rupeesText(rupees: number) {
  return `₹${WHOLE.format(rupees)}`
}

export function aLot(paise: number, units: number) {
  return (paise * units) / PAISE
}

export function isALot(show: Shows) {
  return show === 'buyer' || show === 'seller'
}

export function cellText(show: Shows, { paise, worth, units }: { paise: number | null; worth: number | null; units: number | null }) {
  if (paise === null) {
    return NOT_TOLD
  }
  if (show === 'worth') {
    return pointsText(paise)
  }
  if (worth === null || (isALot(show) && units === null)) {
    return NOT_TOLD
  }
  const changed = paise - worth
  if (show === 'change') {
    return signedText(changed, (each) => pointsText(each))
  }
  return signedText(aLot(show === 'buyer' ? changed : -changed, units ?? 0), (each) => WHOLE.format(each))
}

export function toneOf(paise: number | null, worth: number | null) {
  if (paise === null || worth === null || worth === 0) {
    return 'none'
  }
  const moved = paise / worth - 1
  const depth = TONES.filter((from) => Math.abs(moved) >= from).length
  return depth === 0 ? 'same' : `${moved < 0 ? 'less' : 'more'}-${depth}`
}

function aheadText(minutes: number) {
  if (minutes === 0) {
    return 'now'
  }
  const hours = Math.floor(minutes / HOUR)
  const isHalf = minutes % HOUR === HOUR / 2
  return minutes < HOUR || !(isHalf || minutes % HOUR === 0) ? `${minutes} min` : `${hours}${isHalf ? '½' : ''} h`
}

export function roomOf({ is_settlement, times, minutes }: WorthRow, show: Shows) {
  if (is_settlement) {
    return undefined
  }
  const [wide, middle] = times === null ? [[90], isALot(show) ? [15, 120] : [15]] : isALot(show) ? [[0.9, 1.1], [1.25]] : [[], [0.9, 1.1]]
  const each = times ?? minutes ?? 0
  return wide.includes(each) ? 'wide' : middle.includes(each) ? 'middle' : undefined
}

export function neededText({ paise, missing }: NeededLevel) {
  if (paise !== null) {
    return levelText(paise)
  }
  return missing === 'at_every_level' ? 'any level' : missing === 'out_of_reach' ? 'too far' : NOT_TOLD
}

export function columnName({ is_settlement, ts, times, iv, minutes }: WorthRow, daysLeft: number): readonly [string, string] {
  if (is_settlement) {
    return ['End', daysLeft === 0 ? 'settled' : DAY.format(ts)]
  }
  if (times !== null) {
    return [ivText(iv), times === 1 ? (minutes === 0 ? 'as now' : 'our rule') : `${times} times`]
  }
  return [istTime(ts), aheadText(minutes ?? 0)]
}

export function columnKey({ minutes, times }: WorthRow) {
  return `${minutes ?? 'end'} ${times ?? ''}`
}

function paysAt(contract: string, strike: number, level: number) {
  const call = contract.startsWith('pe') ? 0 : Math.max(0, level - strike)
  const put = contract.startsWith('ce') ? 0 : Math.max(0, strike - level)
  return call + put
}

export function madeOf({ contract, strike_paise: strike, levels_paise: levels }: TableAnswer, { is_settlement, minutes, paise }: WorthRow, at: number) {
  const worth = paise[at] ?? null
  if (is_settlement || worth === null || strike === null) {
    return null
  }
  const pays = paysAt(contract, strike, levels[at])
  const time = worth - pays
  return `${exactText(worth)} = ${exactText(pays)} worth ${minutes === 0 ? 'now' : 'then'} ${time < 0 ? MINUS : '+'} ${exactText(Math.abs(time))} time value`
}

export function whenText({ is_settlement, ts }: WorthRow) {
  return is_settlement ? 'at the settlement' : `at ${istTime(ts)}`
}

export function refusedText(reason: WhatIfReason) {
  return REFUSED[reason] ?? `The table is not known: ${reasonWords(reason)}.`
}

export function countsWith({ now: { price_paise: price, price_is, last_trade_paise: last, iv } }: TableAnswer) {
  const with_ = `a volatility of ${ivText(iv)}`
  if (price_is === 'by_the_rule' && last !== null) {
    return `Its last trade, ${exactText(last)}, does not fit the other prices, so the table counts by our rule: it costs ${exactText(price)}, with ${with_}.`
  }
  return price_is === 'by_the_rule' ? `By our rule it costs ${exactText(price)} there, with ${with_}.` : `At ${exactText(price)} the market counts with ${with_}.`
}

export function priceToSee({ highest }: TableAnswer, isTyped: boolean) {
  if (isTyped) {
    return 'Price to see: typed by you.'
  }
  return highest === null ? 'It has no price since 9:30 yet.' : `Price to see: its highest since 9:30, at ${istTime(highest.ts)}.`
}
