import type { Chain } from '../api/types/market'

export const NO_SPOT = 'the spot is unknown at this second, so no strike is ATM'
export const OFF_AXIS = 'the spot lies more than half a strike gap beyond the listed strikes, so no strike is ATM'
const NO_STRIKES = 'no strike is listed, so no strike is ATM'

export type Atm = { strike: number; why: null } | { strike: null; why: string }

function nearest(listed: readonly number[], spot: number) {
  const nearer = (best: number, strike: number) => {
    const gap = Math.abs(strike - spot) - Math.abs(best - spot)
    return gap < 0 || (gap === 0 && strike < best) ? strike : best
  }
  return listed.reduce(nearer)
}

function beyondHalfAGap(listed: readonly number[], spot: number) {
  const lowest = listed[0]
  const highest = listed[listed.length - 1]
  const lowGap = listed.length > 1 ? listed[1] - lowest : null
  const highGap = listed.length > 1 ? highest - listed[listed.length - 2] : null
  const past = (by: number, gap: number | null) => by > 0 && (gap === null || 2 * by > gap)
  return past(lowest - spot, lowGap) || past(spot - highest, highGap)
}

export function atmOf(chain: Chain): Atm {
  const spot = chain.spot_paise
  if (spot === null) {
    return { strike: null, why: NO_SPOT }
  }
  const listed = chain.strikes.map((row) => row.strike_paise).toSorted((left, right) => left - right)
  if (listed.length === 0) {
    return { strike: null, why: NO_STRIKES }
  }
  if (beyondHalfAGap(listed, spot)) {
    return { strike: null, why: OFF_AXIS }
  }
  return { strike: nearest(listed, spot), why: null }
}

export function atmStrike(chain: Chain) {
  return atmOf(chain).strike
}
