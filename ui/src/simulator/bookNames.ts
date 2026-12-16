import type { BookInstrument, BookLeg, BookSide, OrderAsked } from '../api/types/book'
import { instrumentName } from '../format/instrument'

type Contract = Pick<BookInstrument, 'kind' | 'expiry' | 'strike_paise'>

export function bookName(underlying: string, { kind, expiry, strike_paise: strike }: Contract) {
  if (kind === 'FUT') {
    return instrumentName({ kind: 'FUT', underlying, expiry, strike_paise: null, option_type: null })
  }
  return instrumentName({ kind: 'OPT', underlying, expiry, strike_paise: strike, option_type: kind })
}

export function asked(instrument: Contract): OrderAsked['instrument'] {
  const { kind, expiry, strike_paise: strike } = instrument
  return kind === 'FUT' || strike === null ? { kind, expiry } : { kind, expiry, strike_paise: strike }
}

export function opposite(side: BookSide): BookSide {
  return side === 'buy' ? 'sell' : 'buy'
}

export function exitOrder(leg: BookLeg): OrderAsked {
  return { instrument: asked(leg.instrument), side: opposite(leg.side), lots: leg.lots }
}

export function sideWord(side: BookSide) {
  return side === 'buy' ? 'Buy' : 'Sell'
}
