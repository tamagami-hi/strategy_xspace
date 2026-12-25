export interface DayRow {
  date: string
  status: string
  trades: number
  gross_pnl_paise: number | null
  spread_slippage_paise: number | null
  charges_paise: number | null
  net_pnl_paise: number | null
  max_open_profit_paise: number | null
  max_open_loss_paise: number | null
  max_profit_ts: number | null
  max_loss_ts: number | null
  dte_nearest: number | null
  weekday: string
  first_entry_ts: number | null
  vix_open_x100: number | null
  vix_entry_x100: number | null
  regime_labels: Record<string, string>
  gaps: number | null
  data_source?: 'store' | 'archive' | 'candles' | null
  kept: boolean
  removed_by: string | null
  unknown?: string[]
  left_out?: { status: string; detail: string } | null
  last_trades?: number
}
export type DteBasis = 'calendar' | 'session'
export interface GapDay {
  date: string
  longest_gap_seconds: number
}
export interface HeldDay {
  date: string
  held: number
}
export interface LeftOutCycle {
  entered: string
  legs: string[]
  trades: number[]
  last_mark_paise: number | null
  last_mark_ts: number | null
  reason?: string
}
export interface DaysPage {
  view: string
  dte_basis?: DteBasis
  crosses_after_gaps?: GapDay[] | null
  held_decisions?: HeldDay[] | null
  left_out_cycles?: LeftOutCycle[] | null
  days: DayRow[]
  not_run?: NotRun[]
}
export interface NotRun {
  reason: 'only_candles' | 'only_archive' | 'other_instruments' | 'unread'
  detail: string
  dates: string[]
}
