import type { PositionRow } from '../../api/types/positions'

export interface Listed {
  trade: PositionRow
  legs: boolean
}

export function idOf(trade: PositionRow) {
  return trade.legs[0].trade_id
}

export function listed(trades: PositionRow[], open: readonly number[]): Listed[] {
  return trades.flatMap((trade) =>
    open.includes(idOf(trade))
      ? [
          { trade, legs: false },
          { trade, legs: true },
        ]
      : [{ trade, legs: false }],
  )
}
