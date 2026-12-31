import type { ChainAnswer, ChainPrice, Missing, WhatIfLineName } from '../../api/types/whatif'
import { counted } from '../../format/counts'
import { strikeText } from '../../format/strike'
import { istTime } from '../../format/time'
import { UNKNOWN } from '../../format/unknown'
import { reasonWords } from '../reasonWords'
import { tradedAt } from './spreadWords'

export type Strike = ChainAnswer['strikes'][number]
export type Side = 'ce' | 'pe'
type Field = 'price' | 'at_the_start' | 'iv' | 'spread'

export const SIDE_NAMES: Record<Side, string> = { ce: 'CE', pe: 'PE' }
export const BEYOND_MARK = '†'
export const BEYOND = `${BEYOND_MARK} Beyond the last strike that traded at the start.`
export const PRESS = 'A press on a price adds its chart.'
export const THE_START = 'the start'
const SIDES: readonly Side[] = ['ce', 'pe']
const AROUND = 10
const NAMED_AT_MOST = 4
const FIELD_WORDS: Record<Field, string> = { price: UNKNOWN, at_the_start: UNKNOWN, iv: 'without an IV', spread: 'without a known spread' }

export function chainName(line: WhatIfLineName) {
  return `Option chain on ${line === 'real' ? 'the real day' : `the ${line} line`}`
}

export function indexText({ ts, spot_paise: spot }: ChainAnswer) {
  return spot === null ? `At ${istTime(ts)} the index is unknown.` : `At ${istTime(ts)} the index stands at ${strikeText(spot)}.`
}

export function optionName(strike: number, side: Side) {
  return `${strikeText(strike)} ${SIDE_NAMES[side]}`
}

export function aroundTheMoney<Row extends { strike_paise: number }>({
  strikes,
  at_the_money_paise: atm,
}: {
  strikes: readonly Row[]
  at_the_money_paise: number | null
}): readonly Row[] {
  const middle = strikes.findIndex(({ strike_paise: strike }) => strike === atm)
  return middle < 0 ? strikes : strikes.slice(Math.max(0, middle - AROUND), middle + AROUND + 1)
}

function reasonOf(missing: Missing, field: Field) {
  return missing[field] ?? missing[`${field}_paise`]
}

function valueOf(price: ChainPrice, field: Field) {
  return { price: price.price_paise, at_the_start: price.at_the_start_paise, iv: price.iv, spread: price.spread_paise }[field]
}

function listed(names: readonly string[]) {
  if (names.length > NAMED_AT_MOST) {
    return counted(names.length, 'prices')
  }
  return names.length === 1 ? names[0] : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`
}

function isUnknown(price: ChainPrice, field: Field) {
  return valueOf(price, field) === null && (field !== 'spread' || price.price_paise !== null)
}

function unknownIn(strikes: readonly Strike[], field: Field, beside: string) {
  const words = field === 'at_the_start' ? `${UNKNOWN} at ${beside}` : FIELD_WORDS[field]
  const absent = strikes.flatMap((row) =>
    SIDES.filter((side) => isUnknown(row[side], field)).map((side) => ({
      name: optionName(row.strike_paise, side),
      reason: reasonWords(reasonOf(row[side].missing, field)),
    })),
  )
  return [...new Set(absent.map(({ reason }) => reason))].map(
    (reason) => `${listed(absent.filter((each) => each.reason === reason).map(({ name }) => name))} ${words}: ${reason}.`,
  )
}

export function unknownNotes(strikes: readonly Strike[], { isWide, hasSpread, beside }: { isWide: boolean; hasSpread: boolean; beside: string }) {
  const fields: Field[] = ['price', 'at_the_start', ...(isWide ? ['iv' as const] : []), ...(hasSpread ? ['spread' as const] : [])]
  return fields.flatMap((field) => unknownIn(strikes, field, beside))
}

function hasOne(strikes: readonly Strike[], isIt: (price: ChainPrice) => boolean) {
  return strikes.some((row) => SIDES.some((side) => isIt(row[side])))
}

export function hasBeyond(strikes: readonly Strike[]) {
  return hasOne(strikes, (price) => price.beyond_traded_strikes)
}

export function leavesNothing(strikes: readonly Strike[]) {
  return hasOne(strikes, (price) => tradedAt(price)?.seller === null)
}
