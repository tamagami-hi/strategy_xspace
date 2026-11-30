import type { Chain, ChainSide, GreeksUnknown } from '../api/types/market'
import { counted } from '../format/counts'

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

const ORDER = Object.keys(CAUSES) as GreeksUnknown[]

export function causeOf(cell: ChainSide | null) {
  const cause = cell?.greeks_unknown
  return cause ? CAUSES[cause] : null
}

export function unknownCauses(chain: Chain) {
  const counts = new Map<GreeksUnknown, number>()
  for (const row of chain.strikes) {
    for (const cell of [row.ce, row.pe]) {
      const cause = cell?.greeks_unknown
      if (cause) {
        counts.set(cause, (counts.get(cause) ?? 0) + 1)
      }
    }
  }
  const sides = [...counts.values()].reduce((sum, count) => sum + count, 0)
  if (sides === 0) {
    return null
  }
  const parts = [...counts.entries()]
    .toSorted(([one, many], [other, more]) => more - many || ORDER.indexOf(one) - ORDER.indexOf(other))
    .map(([cause, count]) => `${count} ${CAUSES[cause].short}`)
  return `IV and delta unknown on ${counted(sides, 'sides')}: ${parts.join(', ')}.`
}
