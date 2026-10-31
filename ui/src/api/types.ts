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
