import type { ChainPrice } from '../../api/types/whatif'

export const SPREADS: readonly (readonly [times: number, name: string])[] = [
  [0, 'Left out'],
  [1, 'As measured'],
  [3, '3 times as wide'],
  [10, '10 times as wide'],
]

export const NO_SPREAD = 'Without the spread: whoever buys pays more, whoever sells gets less.'
export const NOTHING = 'A seller gets nothing where half of the spread is as much as the price.'

export interface Traded {
  buyer: number
  seller: number | null
}

export function tradedAt({ price_paise: price, spread_paise: spread }: ChainPrice): Traded | null {
  if (price === null || spread === null) {
    return null
  }
  const buyer = price + Math.ceil(spread / 2)
  const seller = buyer - spread
  return { buyer, seller: seller > 0 ? seller : null }
}

export function spreadNotes(times: number, isWide: boolean) {
  const start = isWide ? ', and on how many past days that spread rests.' : ', on how many past days that spread rests, and the price at the start.'
  const below = `In small type below each price: what a buyer pays, what a seller gets${start}`
  return times === 1 ? [below] : [below, `The spread is ${times} times the one measured on those days.`]
}
