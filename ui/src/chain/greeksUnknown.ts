import type { ChainSide, GreeksUnknown } from '../api/types/market'

interface Words {
  short: string
  full: string
}

const CAUSES: Record<GreeksUnknown, Words> = {
  no_risk_free_rate: { short: 'no rate entered', full: 'no risk-free rate is entered for the day' },
  unclassified: { short: 'no exchange', full: "the underlying's exchange is not classified" },
  no_session: { short: 'no session', full: 'no session is in force on the expiry date' },
  expired: { short: 'expired', full: 'the second is at or after the expiry' },
  no_forward: { short: 'no forward', full: 'no strike has a bid and an ask on both sides, so the forward is unknown' },
  no_quote: { short: 'no bid or ask', full: 'no bid and no ask' },
  no_bid: { short: 'no bid', full: 'no bid' },
  no_ask: { short: 'no ask', full: 'no ask' },
  ask_under_bid: { short: 'ask under bid', full: 'the ask is under the bid' },
  under_intrinsic: { short: 'under intrinsic value', full: 'the mid of the bid and ask is at or under the intrinsic value' },
  over_upper_bound: { short: 'over its upper bound', full: 'the mid of the bid and ask is at or over the upper bound' },
  solver: { short: 'no volatility fits', full: 'no volatility gives the mid of the bid and ask' },
}

const NOR_THE_OTHER = 'and the other side of the strike has no IV either'

const FROM_CLOSES: Partial<Record<GreeksUnknown, Words>> = {
  no_forward: { short: 'no forward', full: 'no strike has a close on both sides, so the forward is unknown' },
  no_quote: { short: 'not traded', full: 'the option did not trade in this minute, so it has no close' },
  under_intrinsic: { short: 'under intrinsic value', full: `the candle's close is at or under the intrinsic value, ${NOR_THE_OTHER}` },
  over_upper_bound: { short: 'over its upper bound', full: `the candle's close is at or over the upper bound, ${NOR_THE_OTHER}` },
  solver: { short: 'no volatility fits', full: `no volatility gives the candle's close, ${NOR_THE_OTHER}` },
}

export function causeOf(cell: ChainSide | null, candles = false) {
  const cause = cell?.greeks_unknown
  if (!cause) {
    return null
  }
  return (candles && FROM_CLOSES[cause]) || CAUSES[cause]
}
