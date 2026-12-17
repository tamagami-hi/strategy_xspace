import type { BookLeg, BookSide, ManualBook, OrderFilled } from '../api/types/book'
import type { Mark } from '../charts/fillMarks'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { known } from '../format/unknown'
import { bookName, opposite } from './bookNames'

const DONE = { buy: 'Bought', sell: 'Sold' } as const
const BY = { manual: '', stop: ', by its stop', target: ', by its target', trail: ', by its trailed stop' } as const

export interface Happened {
  key: string
  ts: number
  side: BookSide
  text: string
}

function lotsText(lots: number) {
  return lots === 1 ? '1 lot' : `${lots} lots`
}

function ofLeg(leg: BookLeg, underlying: string): Happened[] {
  const name = bookName(underlying, leg.instrument)
  const again = leg.made_by ? `, re-entry ${leg.made_by.reentry} of leg ${leg.made_by.leg}` : ''
  const entry = { key: `${leg.id} in`, ts: leg.entry_ts, side: leg.side, text: `${DONE[leg.side]} ${lotsText(leg.entered_lots)} of ${name} at ${formatRupees(leg.entry_paise)}${again}` }
  const exits = leg.exits.map((exit, at) => {
    const side = opposite(leg.side)
    const realised = known(exit.realised_paise, formatRupees)
    return { key: `${leg.id} out ${at}`, ts: exit.ts, side, text: `${DONE[side]} ${lotsText(exit.lots)} of ${name} at ${formatRupees(exit.price_paise)}, realised ${realised}${BY[exit.reason ?? 'manual']}` }
  })
  return [entry, ...exits]
}

function ageText({ ts, price_ts: priced, price_age_seconds: age }: OrderFilled) {
  const price = `its last price at ${istSeconds(priced)}`
  return age === 0 ? `${price}, the order’s own second` : `${price}, ${age} s before the order at ${istSeconds(ts)}`
}

export function filledText(filled: OrderFilled, underlying: string) {
  const name = bookName(underlying, filled.instrument)
  return `${DONE[filled.side]} ${lotsText(filled.lots)} of ${name} at ${formatRupees(filled.price_paise)}, ${ageText(filled)}`
}

export function activityOf(book: ManualBook | null, underlying: string): Happened[] {
  return (book?.legs ?? []).flatMap((leg) => ofLeg(leg, underlying)).toSorted((first, second) => first.ts - second.ts)
}

export function refusedOf(book: ManualBook | null, underlying: string) {
  return (book?.refused ?? []).map((order, at) => ({
    key: `refused ${at}`,
    ts: order.ts,
    side: undefined,
    text: `Refused: ${order.side} ${lotsText(order.lots)} of ${bookName(underlying, order.instrument)}: ${order.words}`,
  }))
}

export function marksOf(happened: readonly Happened[]): Mark[] {
  return happened.map(({ ts, side, text }) => ({ ts, side, text: `${istSeconds(ts)} ${text}` }))
}
