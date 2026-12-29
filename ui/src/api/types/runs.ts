import type { SpecialSessions } from './adjustments'
import type { FillModel, Job, Metrics, VixRule } from '../types'
import type { AnalysisListItem } from './analysisList'

export interface JobTarget {
  run_id?: string
  sweep_id?: string
  analysis_id?: string
}
export interface JobProgress {
  days_done?: number
  days_total?: number
  days_traded?: number
  trials_done?: number
  trials_running?: number
  trials_total?: number
}
export type JobAnalysis = Pick<AnalysisListItem, 'subject_kind' | 'subjects'> & { title?: string }
export interface JobRow extends Omit<Job, 'target' | 'progress'> {
  target: JobTarget
  progress: JobProgress | null
  created_ts: number
  started_ts: number | null
  finished_ts: number | null
  analysis?: JobAnalysis | null
}
export interface RunSummary {
  id: string
  name: string
  strategy: { id: string; name: string; version: number }
  date_from: string
  date_to: string
  status: string
  days_done: number | null
  days_total: number | null
  metrics: Metrics | null
}
export interface SharedRun {
  run_id: string
  name: string
  owner: { username: string }
  strategy_name: string
  shared_ts: number
  metrics: Metrics | null
}
export type Traded = 'options' | 'futures' | 'equity'
export type DataMode = 'per_second' | 'ohlc' | 'hybrid'
export type RunFillModel = FillModel | 'next_bar_open'
export type ParamValue = number | string
export interface ParamRef {
  param: string
}
export type ParamSweep = { values: ParamValue[] } | { from: ParamValue; to: ParamValue; step: ParamValue }
export interface DeclaredParameter {
  value: ParamValue
  sweep: ParamSweep | null
}
export interface SetupFilters {
  dte: number[] | null
  weekdays: string[] | null
  vix: (VixRule & { origin?: string | null }) | null
  excluded_dates?: string[] | null
}
export interface SetupSpec {
  underlying: { type: 'index'; name: string } | { type: 'stock'; symbol: string }
  strategy_type: { type: 'intraday' | 'btst' | 'positional'; entry_dte?: number | ParamRef; exit_dte?: number | ParamRef }
  legs: { instrument: { type: 'option' | 'future' | 'equity' } }[]
  parameters: Record<string, DeclaredParameter>
  filters: SetupFilters
  slippage: { pct_of_premium: number | ParamRef | null }
}
export interface StandInsFound {
  notes: string[]
}
export interface SetupVersion {
  version: number
  one_minute_only?: string | null
  reads_derivatives?: boolean | null
  own_rows_from?: string | null
  spec: SetupSpec
}
export interface RunCandles {
  path: string
  slippage_paise: number
  iv: string
  delta?: string
  entry_iv?: string
  prefer?: 'seconds' | 'minutes'
}
export interface RunFieldsBody {
  date_from: string
  date_to: string
  data_mode: DataMode
  bar_timeframe: string | null
  fill_model: RunFillModel
  fill_delay_seconds: number | null
  capital_paise: number | null
  brokerage_plan_id: number | null
  include_untrusted_days: boolean
  special_sessions?: SpecialSessions
  candles?: RunCandles
}
export interface RunBody extends RunFieldsBody {
  benchmark_sharpe?: number | null
  strategy_id: string
  strategy_version: number
  name: string
}
export type { MarketDay } from './market'
