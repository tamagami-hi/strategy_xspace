import type { Metric } from '../types'

export type TradeUnit = 'legs' | 'positions'

export interface Counted {
  legs?: Metric
  trades_counted?: TradeUnit
}
