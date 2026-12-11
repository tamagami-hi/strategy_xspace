import type { BookLeg } from '../api/types/book'
import type { Greeks, LegCause, Payoff, PayoffLeg } from '../api/types/payoff'

export const GREEKS = [
  ['delta', 'Delta', 2],
  ['gamma', 'Gamma', 4],
  ['theta', 'Theta', 2],
  ['vega', 'Vega', 2],
] as const

export type GreekName = (typeof GREEKS)[number][0]

export function greekText(value: number, places: number) {
  return value.toLocaleString('en-IN', { minimumFractionDigits: places, maximumFractionDigits: places })
}

function divided(greeks: Greeks, by: number): Greeks {
  return { delta: greeks.delta / by, gamma: greeks.gamma / by, theta: greeks.theta / by, vega: greeks.vega / by }
}

function lotSizeOf(leg: PayoffLeg, book: readonly BookLeg[]) {
  return book.find((each) => each.id === leg.leg)?.lot_size ?? null
}

export function legGreeks(leg: PayoffLeg, book: readonly BookLeg[], timesLot: boolean): Greeks | null {
  const size = lotSizeOf(leg, book)
  if (leg.greeks === null || size === null) {
    return null
  }
  return timesLot ? leg.greeks : divided(leg.greeks, size)
}

export function totalGreeks(payoff: Payoff, book: readonly BookLeg[], timesLot: boolean): Greeks | null {
  if (payoff.greeks === null) {
    return null
  }
  if (timesLot) {
    return payoff.greeks
  }
  const each = payoff.legs.map((leg) => legGreeks(leg, book, false))
  return each.every((one) => one !== null)
    ? each.reduce<Greeks>((sum, one) => ({ delta: sum.delta + one.delta, gamma: sum.gamma + one.gamma, theta: sum.theta + one.theta, vega: sum.vega + one.vega }), {
        delta: 0,
        gamma: 0,
        theta: 0,
        vega: 0,
      })
    : null
}

const NO_LOT_SIZE = 'a leg’s lot size is not in the book'

export function causesText(causes: readonly LegCause[]) {
  const words = causes.map((cause) => (cause.leg === null ? cause.words : `leg ${cause.leg}: ${cause.words}`))
  return words.length === 0 ? NO_LOT_SIZE : [...new Set(words)].join('; ')
}
