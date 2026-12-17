import type { BookLeg, BookSide, ManualBook, OrderAsked } from '../api/types/book'
import type { TradeToggles } from '../chain/TradeButtons'
import { exitOrder } from './bookNames'

type Contract = OrderAsked['instrument']

const SIDES: readonly BookSide[] = ['buy', 'sell']

function isOpenOn(leg: BookLeg, { kind, expiry, strike_paise: strike }: Contract) {
  const held = leg.instrument
  return leg.lots > 0 && held.kind === kind && held.expiry === expiry && held.strike_paise === (strike ?? null)
}

function openLegs(book: ManualBook | null, contract: Contract, side: BookSide) {
  return (book?.legs ?? []).filter((leg) => leg.side === side && isOpenOn(leg, contract))
}

export function cancelOf(book: ManualBook | null, contract: Contract, side: BookSide): OrderAsked | null {
  const open = openLegs(book, contract, side)
  if (open.length === 0) {
    return null
  }
  return { ...exitOrder(open[0]), lots: open.reduce((sum, leg) => sum + leg.lots, 0) }
}

export function togglesOf(book: ManualBook | null, contract: Contract, onOrder: (order: OrderAsked) => void): TradeToggles {
  return {
    held: SIDES.filter((side) => openLegs(book, contract, side).length > 0),
    onTrade: (side, lots) => onOrder({ instrument: contract, side, lots }),
    onCancel: (side) => {
      const cancel = cancelOf(book, contract, side)
      if (cancel !== null) {
        onOrder(cancel)
      }
    },
  }
}
