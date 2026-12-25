import type { Metric } from '../api/types'
import type { Counted, TradeUnit } from '../api/types/positions'
import { counted } from './counts'

export const BY_POSITION_NOTE = 'A trade is everything held from the first entry until nothing is left open, all its legs together.'
export const BY_LEG_NOTE = 'Counted by leg: this run was kept before whole trades were counted, so each leg counts as a trade of its own.'

export function tradeUnit(metrics: { trades_counted?: TradeUnit } | null | undefined): TradeUnit {
  return metrics?.trades_counted === 'positions' ? 'positions' : 'legs'
}

export function tradeWord(metrics: { trades_counted?: TradeUnit } | null | undefined) {
  return tradeUnit(metrics) === 'positions' ? 'trades' : 'legs'
}

export function legsText(legs: Metric | undefined) {
  return legs === undefined || legs.value === null ? null : counted(legs.value, 'legs')
}

export function tradesText(metrics: Counted & { trades: Metric }) {
  const unit = tradeUnit(metrics)
  const trades = counted(metrics.trades.value, tradeWord(metrics))
  const legs = unit === 'positions' ? legsText(metrics.legs) : null
  return legs === null ? trades : `${trades}, ${legs}`
}

export function countedNote(unit: TradeUnit) {
  return unit === 'positions' ? BY_POSITION_NOTE : BY_LEG_NOTE
}
