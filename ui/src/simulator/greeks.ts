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

function perUnit(leg: PayoffLeg, greeks: Greeks): Greeks {
  return leg.quantity === 0 ? greeks : divided(greeks, Math.abs(leg.quantity))
}

export function legGreeks(leg: PayoffLeg, whole: boolean): Greeks | null {
  if (leg.greeks === null) {
    return null
  }
  return whole ? leg.greeks : perUnit(leg, leg.greeks)
}

function summed(each: readonly Greeks[]): Greeks {
  return each.reduce<Greeks>((sum, one) => ({ delta: sum.delta + one.delta, gamma: sum.gamma + one.gamma, theta: sum.theta + one.theta, vega: sum.vega + one.vega }), {
    delta: 0,
    gamma: 0,
    theta: 0,
    vega: 0,
  })
}

function perLotSize(leg: PayoffLeg): Greeks | null {
  if (leg.greeks === null) {
    return null
  }
  return leg.quantity === 0 || leg.open_lots === 0 ? leg.greeks : divided(leg.greeks, Math.abs(leg.quantity) / leg.open_lots)
}

export const PER_LOT_SIZE = 'per unit of the lot size'

export function totalGreeks(payoff: Payoff, whole: boolean): Greeks | null {
  if (payoff.greeks === null) {
    return null
  }
  if (whole) {
    return payoff.greeks
  }
  const each = payoff.legs.map(perLotSize)
  return each.every((one) => one !== null) ? summed(each as Greeks[]) : null
}

const NO_CAUSE = 'the payoff names no cause'

export function causesText(causes: readonly LegCause[]) {
  const words = causes.map((cause) => (cause.leg === null ? cause.words : `leg ${cause.leg}: ${cause.words}`))
  return words.length === 0 ? NO_CAUSE : [...new Set(words)].join('; ')
}
