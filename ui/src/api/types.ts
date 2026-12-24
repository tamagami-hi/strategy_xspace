import type { SpecialSessions } from './types/adjustments'
import type { Counted, TradeUnit } from './types/positions'
import type { TradeCandle } from './types/tradeCandle'
export type ServiceStatus = 'ok' | 'unconfigured'

export type DatabaseStatus = 'ok' | 'unreachable' | 'unconfigured'

export interface Health {
  status: ServiceStatus
  version: string
  db: DatabaseStatus
}

export interface Problem {
  path?: string
  problem?: string
  code?: string
  message?: string
  kind?: string
  id?: string
  name?: string
}
export interface ErrorEnvelope {
  error: {
    code: string
    message: string
    details?: Problem[]
    request_id?: string
  }
}
export interface RateStale {
  kind: 'risk_free_rate_stale'
  last_entered_ts: number | null
  last_fetched_ts: number | null
}
export interface LotRefreshFailed {
  kind: 'lot_refresh_failed'
  failed_ts: number
  error: string | null
}
export interface RateImportFailed {
  kind: 'rate_import_failed'
  failed_ts: number
  error: string | null
}
export type Reminder = RateStale | LotRefreshFailed | RateImportFailed
export interface Me {
  user: { id: string; username: string; role: 'admin' | 'user'; must_change_password: boolean }
  csrf_token: string
  access_email: string
  session_expires_ts: number
  reminders: Reminder[]
  unread_notifications?: number
}
export interface Account {
  id: string
  username: string
  role: string
  active: boolean
  must_change_password: boolean
  created_ts: number
  last_login_ts: number | null
}
export interface Page<T> {
  items: T[]
  next_cursor: string | null
  total: number | null
}
export interface Items<T> {
  items: T[]
}
export interface Identity {
  access_email: string | null
}
export interface LoginReply {
  user: Me['user']
  csrf_token: string
}
export interface MarketStatus {
  trading_day: boolean
  session_open: boolean
  opens_ts: number | null
  closes_ts: number | null
  hold_on: boolean
  work_held: boolean
  held_jobs: number
  queued_work_starts_ts: number | null
  holidays_entered: boolean
}
export interface Reason {
  code: string
  instrument: string | null
  message: string
}
export interface InstrumentEntry {
  instrument: 'spot' | 'options' | 'futures' | 'equity'
  source: string
  canonical?: boolean
  first_date: string | null
  last_date: string | null
  days: number
  trusted_days?: number
  backtestable?: boolean
  reasons?: Reason[]
}
export interface UnderlyingEntry {
  name: string
  kind: 'index' | 'stock'
  exchange: string | null
  instruments: InstrumentEntry[]
  untrusted_days: string[]
  unscanned_days: string[]
  backtestable: boolean
  reasons: Reason[]
  sources?: ('seconds' | 'minutes')[]
  minute_instruments?: InstrumentEntry['instrument'][]
}
export interface Catalogue {
  as_of_ts: number
  range: { from: string | null; to: string | null } | null
  include_untrusted_days: boolean
  underlyings: UnderlyingEntry[]
}
export interface Validated {
  valid: true
  warnings: { code: string; path: string; message: string }[]
}
export interface StrategySummary {
  id: string
  name: string
  latest_version: number
  updated_ts: number
  runs: number
  underlyings: string[]
}
export interface StrategyDetail {
  id: string
  name: string
  latest_version: number
  versions: { version: number; created_ts: number; underlying: string | null }[]
}
export interface VixRule {
  op: 'above' | 'below'
  value_x100: number
  at: 'entry' | 'day_open'
  origin?: string | null
}
export interface BaseFilters {
  dte: number[] | null
  weekdays: string[] | null
  vix: VixRule | null
  excluded_dates?: string[] | null
}
export interface StrategyVersion {
  version: number
  spec: {
    underlying: { type: string; name: string }
    strategy_type: { type: string }
    filters: BaseFilters
    slippage: { pct_of_premium: number | null }
  }
}
export type FillModel = 'next_touch' | 'same_touch' | 'ltp'
export interface NewRun {
  strategy_id: string
  strategy_version: number
  name: string
  date_from: string
  date_to: string
  data_mode: 'per_second'
  bar_timeframe: null
  fill_model: FillModel
  capital_paise: number | null
  brokerage_plan_id: number | null
  include_untrusted_days: boolean
}
export interface RunCreated {
  run_id: string
  job_id: string
  position_in_queue: number
  starts_after_ts: number | null
}
export interface Job {
  job_id: string
  kind: string
  target: { run_id?: string }
  status: string
  progress: { days_done?: number; days_total?: number; days_traded?: number } | null
  reason: string | null
  starts_after_ts: number | null
  error: string | null
}
export interface Metric {
  value: number | null
  n: number
  unit: string
  ci?: number[]
  needs?: 'capital' | 'rate' | 'benchmark'
  date?: string
  episode?: { start: string | null; trough: string | null; recovery: string | null }
  censored?: boolean
  cause?: string
}
export type MetricKey =
  | 'gross_pnl'
  | 'slippage_measured'
  | 'slippage_pct'
  | 'charges'
  | 'net_pnl'
  | 'trades'
  | 'days_total'
  | 'days_traded'
  | 'pi'
  | 'win_rate'
  | 'avg_win'
  | 'avg_loss'
  | 'best_day'
  | 'worst_day'
  | 'max_drawdown'
  | 'max_drawdown_trading_days'
  | 'max_drawdown_calendar_days'
export type Metrics = Record<MetricKey, Metric> & { labels: string[]; family_trials?: number } & Counted
export interface ChargeRowUsed {
  id: number
  exchange: string
  instrument_kind: string
  component: string
  side: string
  effective_from: string
  verified: boolean
}
export interface LotSizeRowUsed {
  id: number
  underlying: string
  instrument_kind: string
  lot_size: number
  first_expiry: string
  verified: boolean
}
export interface RunAnalysis {
  analysis_id: string
  adjustment_id: string | null
  kind: string
  status: string
}
export interface RunDetail {
  id: string
  name: string
  fill_delay_seconds: number
  strategy: { id: string; name: string; version: number }
  date_from: string
  date_to: string
  capital_paise: number | null
  benchmark_sharpe: number | null
  base_view: { filters: BaseFilters; slippage: { pct_of_premium: number | null } }
  special_sessions?: SpecialSessions
  status: string
  current_adjustment_id: string | null
  days_done: number | null
  days_total: number | null
  owner: { username: string }
  shared_by: string | null
  sweep_id?: string | null
  candles?: { delta?: string } | null
  error: string | null
  analyses: RunAnalysis[]
  job: (Job & { progress: { charge_rows?: ChargeRowUsed[]; lot_size_rows?: LotSizeRowUsed[] } | null }) | null
}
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
}
export interface TradeRow {
  trade_id: number
  leg: number
  key: string
  underlying: string
  option_type: string | null
  strike_paise: number | null
  expiry: string | null
  dte: number | null
  entry_ts: number
  exit_ts: number | null
  entry_date: string
  weekday: string
  side: string
  quantity: number
  entry_price_paise: number
  exit_price_paise: number | null
  gross_pnl_paise: number | null
  spread_slippage_paise: number | null
  charges_nano_paise: string | null
  net_pnl_nano_paise: string | null
  mae_paise: number | null
  mfe_paise: number | null
  holding_seconds: number | null
  exit_reason: string | null
  pct_slippage_nano_paise: string | null
  unknown?: string[]
  position?: number | null
  entry_candle?: TradeCandle | null
  exit_candle?: TradeCandle | null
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
export interface TradesPage {
  view: string
  dte_basis?: DteBasis
  items: TradeRow[]
  next_cursor: string | null
  total: number | null
  metrics: Pick<Metrics, 'trades' | 'win_rate' | 'avg_win' | 'avg_loss'> & { legs?: number; trades_counted?: TradeUnit }
  unknown?: { parts: string[]; trades: number }
  left_out?: TradeRow[]
}
export interface EquityPoint {
  ts?: number
  date: string
  equity_paise: number | null
}
export interface EquityCurve {
  view: string
  resolution: 'day' | 'downsampled'
  points: EquityPoint[]
  thinned?: Thinned
}
export interface Thinned {
  points_total: number
  steps_per_day?: number
  days_per_step?: number
}
export interface FillRow {
  fill_id: number
  ts: number
  date: string
  leg: number
  side: 'buy' | 'sell'
  quantity: number
  reason: string
  brokerage_orders?: number
  freeze_qty?: number | null
  left_out?: boolean
}
export interface EventRow {
  ts: number
  date: string
  kind: string
  leg: number | null
  key: string | null
  detail: unknown
}
export type { BreakdownBy, BreakdownRow } from './types/breakdown'
export type { TradeCandle } from './types/tradeCandle'
export type { Settings, AdjustmentRow, Applied, SpecialSessions } from './types/adjustments'
export type { RateRow, HolidayRow, SpecialSessionRow, PlanRow } from './types/adminRows'
