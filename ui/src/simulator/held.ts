import type { BookLeg, BookSide, ManualBook, OrderAsked } from '../api/types/book'
import type { TradeToggles } from '../chain/TradeButtons'
import { opposite } from './bookNames'

type Contract = OrderAsked['instrument']

export interface BookMoves {
  order: (asked: OrderAsked) => void
  undo: (legs: readonly number[], then?: OrderAsked) => void
}

const SIDES: readonly BookSide[] = ['buy', 'sell']

function isOpenOn(leg: BookLeg, { kind, expiry, strike_paise: strike }: Contract) {
  const held = leg.instrument
  return leg.lots > 0 && held.kind === kind && held.expiry === expiry && held.strike_paise === (strike ?? null)
}

function openLegs(book: ManualBook | null, contract: Contract, side: BookSide) {
  return (book?.legs ?? []).filter((leg) => leg.side === side && isOpenOn(leg, contract)).map((leg) => leg.id)
}

export function togglesOf(book: ManualBook | null, contract: Contract, moves: BookMoves): TradeToggles {
  return {
    held: SIDES.filter((side) => openLegs(book, contract, side).length > 0),
    onTrade: (side, lots) => {
      const asked = { instrument: contract, side, lots }
      const other = openLegs(book, contract, opposite(side))
      if (other.length > 0) {
        moves.undo(other, asked)
      } else {
        moves.order(asked)
      }
    },
    onCancel: (side) => moves.undo(openLegs(book, contract, side)),
  }
}
