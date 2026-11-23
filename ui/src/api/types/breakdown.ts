export type BreakdownBy = 'dte' | 'weekday' | 'month' | 'hour' | 'exit_reason' | 'leg' | 'vix_band'
export interface BreakdownRow {
  key: string
  trades: number
  win_rate: number | null
  net_pnl_paise: number | null
  avg_win_paise: number | null
  avg_loss_paise: number | null
  max_profit_paise: number | null
  max_loss_paise: number | null
  unknown?: string[]
}
