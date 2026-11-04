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
}
export interface ErrorEnvelope {
  error: {
    code: string
    message: string
    details?: Problem[]
    request_id?: string
  }
}
export interface Reminder {
  kind: 'risk_free_rate_stale'
  last_entered_ts: number | null
}
export interface Me {
  user: { id: string; username: string; email: string; role: 'admin' | 'user'; must_change_password: boolean }
  csrf_token: string
  access_email: string
  session_expires_ts: number
  reminders: Reminder[]
}
export interface Account {
  id: string
  username: string
  email: string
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
export interface RateRow {
  id: number
  effective_from: string
  rate_pct: string
  rate_ppb: number
  entered_by: { id: string; username: string }
  entered_ts: number
  note: string | null
}
export interface HolidayRow {
  id: number
  date: string
  exchange: 'NSE' | 'BSE'
  description: string
  source: string
  entered_by: { username: string }
  entered_ts: number
}
export interface PlanRow {
  id: number
  name: string
  instrument_kind: string
  per_order_paise: number | null
  pct: string | null
  pct_ppb: number | null
  cap_paise: number | null
  effective_from: string
  source: string
  verified: boolean
  verified_ts: number | null
  note: string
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
  unregistered_days: string[]
  backtestable: boolean
  reasons: Reason[]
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
}
export interface StrategyDetail {
  id: string
  name: string
  latest_version: number
  versions: { version: number; created_ts: number }[]
}
export interface VixRule {
  op: 'above' | 'below'
  value_x100: number
  at: 'entry' | 'day_open'
}
export interface BaseFilters {
  dte: number[] | null
  weekdays: string[] | null
  vix: VixRule | null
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
  unit: 'paise' | 'count' | 'ratio'
  date?: string
  episode?: { start: string | null; trough: string | null; recovery: string | null }
  censored?: boolean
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
export type Metrics = Record<MetricKey, Metric> & { labels: string[]; family_trials?: number }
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
export interface RunDetail {
  id: string
  name: string
  strategy: { id: string; name: string; version: number }
  date_from: string
  date_to: string
  status: string
  current_adjustment_id: string | null
  days_done: number | null
  days_total: number | null
  shared_by: string | null
  error: string | null
  job: (Job & { progress: { charge_rows?: ChargeRowUsed[]; lot_size_rows?: LotSizeRowUsed[] } | null }) | null
}
export interface DayRow {
  date: string
  status: string
  trades: number
  net_pnl_paise: number | null
  kept?: boolean
}
export interface TradeRow {
  trade_id: number
  leg: number
  option_type: string
  strike_paise: number
  dte: number
  weekday: string
  side: string
  quantity: number
  entry_ts: number
  exit_ts: number | null
  entry_price_paise: number
  exit_price_paise: number | null
  gross_pnl_paise: number | null
  charges_nano_paise: string | null
  net_pnl_nano_paise: string | null
  exit_reason: string | null
}
export interface TradesPage {
  view: string
  items: TradeRow[]
  next_cursor: string | null
  total: number | null
  metrics: Pick<Metrics, 'trades' | 'win_rate' | 'avg_win' | 'avg_loss'>
}
export interface EquityPoint {
  date: string
  equity_paise: number | null
}
export interface Settings {
  slippage_pct_ppb: number | null
  slippage_scope: 'every_fill' | 'entry_only' | 'exit_only'
  vix: VixRule | null
  dte: number[] | null
  weekdays: string[] | null
}
export interface AdjustmentRow {
  adjustment_id: string
  settings: Settings
  created_ts: number
  created_by: string
  metrics: Metrics
}
export interface Applied {
  adjustment_id: string
  settings: Settings
  metrics: Metrics
  trial_recorded: boolean
}
