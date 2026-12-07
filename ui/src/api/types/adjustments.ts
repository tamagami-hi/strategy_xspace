import type { Metrics, VixRule } from '../types'

export type SpecialSessions = 'include' | 'leave_out'
export interface Settings {
  slippage_pct_ppb: number | null
  slippage_scope: 'every_fill' | 'entry_only' | 'exit_only'
  vix: VixRule | null
  dte: number[] | null
  weekdays: string[] | null
  excluded_dates: string[] | null
  regimes: Record<string, string[]> | null
  special_sessions?: SpecialSessions
}
export interface AdjustmentRow {
  adjustment_id: string
  settings: Settings
  special_sessions?: SpecialSessions
  created_ts: number
  created_by: string
  metrics: Metrics
  analysis_status: string | null
}
export interface Applied {
  adjustment_id: string
  settings: Settings
  special_sessions?: SpecialSessions
  metrics: Metrics
  trial_recorded: boolean
  analysis_id: string | null
  analysis_starts_after_ts: number | null
}
