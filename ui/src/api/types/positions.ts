import type { Metric, TradeRow, TradesPage } from '../types'

export type TradeUnit = 'legs' | 'positions'

export interface Counted {
  legs?: Metric
  trades_counted?: TradeUnit
}

export interface PositionRow {
  position: number | null
  underlying: string
  entry_ts: number
  exit_ts: number | null
  entry_date: string
  weekday: string
  dte: number | null
  vix_entry_x100: number | null
  exit_reasons: string[]
  holding_seconds: number | null
  gross_pnl_paise: number | null
  spread_slippage_paise: number | null
  charges_nano_paise: string | null
  pct_slippage_nano_paise: string | null
  net_pnl_nano_paise: string | null
  unknown?: string[]
  legs: TradeRow[]
}

export type PositionsPage = Omit<TradesPage, 'items'> & { items: PositionRow[] }
