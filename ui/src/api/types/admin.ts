import type { Account, Job, Page, Problem, StrategySummary } from '../types'
export interface CostRow {
  id: number
  source: string
  verified: boolean
  verified_ts: number | null
  note: string
}
export interface LotRow extends CostRow {
  underlying: string
  instrument_kind: string
  lot_size: number
  first_expiry: string
}
export interface FreezeRow extends CostRow {
  underlying: string
  instrument_kind: string
  freeze_qty: number
  effective_from: string
}
export interface ChargeRow extends CostRow {
  exchange: string
  instrument_kind: string
  component: string
  side: string
  basis: string
  rate_ppb: number
  rate_pct: string
  applies_to: string[] | null
  effective_from: string
}
export interface SessionRow extends CostRow {
  exchange: string
  segment: string
  open: string
  close: string
  expiring_index_close: string | null
  effective_from: string
}
export interface NewLot {
  underlying: string
  instrument_kind: string
  lot_size: number
  first_expiry: string
  note: string | null
}
export interface NewFreeze {
  underlying: string
  instrument_kind: string
  freeze_qty: number
  effective_from: string
  note: string | null
}
export interface NewCharge {
  exchange: string
  instrument_kind: string
  component: string
  side: string
  basis: string
  rate_pct: string
  applies_to: string[] | null
  effective_from: string
  note: string | null
}
export interface NewSession {
  exchange: string
  segment: string
  open: string
  close: string
  expiring_index_close: string | null
  effective_from: string
  note: string | null
}
export interface NewPlan {
  name: string
  instrument_kind: string
  per_order_paise: number | null
  pct: string | null
  cap_paise: number | null
  effective_from: string
  note: string | null
}
export interface LotsImported {
  symbols: number
  months: string[]
  inserted: number
  unchanged: number
  index_rows_left: number
}
export interface LotConflict extends Problem {
  underlying: string
  instrument_kind: string
  first_expiry: string
  lot_size: number
  file_lot_size: number
}
export interface AdminAccount extends Account {
  storage_quota_bytes: number | null
}
export interface AccountIssued {
  user: AdminAccount
  one_time_password: string
}
export interface AccountChange {
  active?: boolean
  storage_quota_bytes?: number | null
}
export interface UserName {
  id: string
  username: string
}
export interface UsageRow {
  user: UserName
  storage_bytes: number
  storage_known: boolean
  runs: number
  sweeps: number
  analyses: number
  running_jobs: number
  last_login_ts: number | null
}
export interface AdminJob extends Job {
  owner: UserName | null
  name: string | null
  created_ts: number
  started_ts: number | null
  finished_ts: number | null
}
export interface JobCancelled {
  job_id: string
  cancelled: boolean
}
export interface AuditRow {
  id: number
  at_ts: number
  actor_id: string | null
  actor_username: string | null
  action: string
  target_kind: string | null
  target_id: string | null
  target_name?: string | null
  access_email: string | null
  address: string | null
  detail: unknown
}
export interface EventRow {
  id: number
  date: string
  kind: string
  description: string
  source: string
  underlying: string | null
  entered_by: UserName
  entered_ts: number
}
export interface NewEvent {
  date: string
  kind: string
  description: string
  source: string
  underlying?: string
}
export interface EventSpanRow {
  id: number
  first_day: string
  last_day: string
  source: string
  entered_by: { username: string }
  entered_ts: number
}
export interface NewEventSpan {
  first_day: string
  last_day: string
  source: string
}
export interface SettingRow {
  key: string
  value: number | boolean | null
  updated_by: UserName | null
  updated_ts: number | null
}
export interface WorkStrategy extends StrategySummary {
  archived: boolean
  copied_from: { strategy_id: string; version: number; owner_username: string | null } | null
}
export interface WorkRun {
  id: string
  name: string
  strategy: { id: string; name: string; version: number }
  date_from: string
  date_to: string
  status: string
  days_done: number | null
  days_total: number | null
}
export interface StoredDay {
  date: string
  bytes: number
  last_replayed_ts: number
}
export interface StoreState {
  configured: boolean
  budget_gib: number | null
  used_bytes: number
  stored_days: number
  days: StoredDay[]
}
export interface Disk {
  path: string
  free_bytes: number | null
  total_bytes: number | null
}
export type MemoryUnknown =
  | 'cgroup_v1'
  | 'no_cgroup'
  | 'no_container_cgroup'
  | 'no_memory_peak'
  | 'unreadable'
  | 'jemalloc_unread'
export interface MemoryFigures {
  current_bytes: number | null
  current_unknown: MemoryUnknown | null
  peak_bytes: number | null
  peak_unknown: MemoryUnknown | null
  allocator: 'system' | 'jemalloc' | 'mimalloc'
  allocated_bytes: number | null
  resident_bytes: number | null
  allocator_unknown: MemoryUnknown | null
}
export interface StorageOverview {
  store: StoreState
  disks: Disk[]
  memory: MemoryFigures
}
export interface Enforced {
  used_bytes: number
  evicted: string[]
  pinned: string[]
}
export interface BudgetSet extends Enforced {
  cache_budget_gib: number
}
export interface TranscodeRange {
  from: string
  to: string
}
export interface TranscodeQueued {
  job_id: string
  days: number
}
export interface JobEnded {
  status: string
  finished_ts: number
  error: string | null
}
export interface ArchiveSource {
  source: string
  days: number
  accepted: number
  refused: number
  left_out: number
  frames: number | null
  refused_frames: number | null
  duplicates: number | null
  axis_untrusted_days: number
  schema_version: number | null
  first_date: string | null
  last_date: string | null
}
export interface LotRefreshSummary {
  file_date: string
  added: number
  corrected: number
  unchanged: number
}
export interface LotRefreshRun extends JobEnded {
  summary: LotRefreshSummary | null
}
export interface LotRefresh {
  configured: boolean
  last: LotRefreshRun | null
}
export interface NewestRate {
  effective_from: string
  rate_ppb: number
  entered_ts: number
  age_days: number
  source: 'admin' | 'rbi_import'
  verified: boolean
}
export type ScanKind = 'archive_chain' | 'archive_matrix' | 'candle'
export interface ScanStates {
  accepted: number
  refused: number
  left_out: number
}
export interface ScanState {
  source_days: Record<ScanKind, ScanStates>
  last_scan: JobEnded | null
}
export interface MarketOverview {
  scan: ScanState | null
  archive: { sources: ArchiveSource[] } | null
  store: StoreState
  candles: CandleFolder
  risk_free_rate: NewestRate | null
  rate_import: RateImportBrief
  lot_refresh: LotRefresh
}
export interface CandleFolder {
  configured: boolean
  available: boolean
}
export interface RateRowInForce {
  id: number | null
  effective_from: string
  rate_ppb: number
}
export type RateDisagreement =
  | { kind: 'same_date'; effective_from: string; row_id: number; row_ppb: number; rbi_ppb: number }
  | { kind: 'not_entered'; effective_from: string; rbi_ppb: number }
  | { kind: 'observed'; week_ended: string; rbi_ppb: number; row: RateRowInForce | null; seen: 'observation' | 'evidence' }
export interface RateChange {
  rate_ppb: number
  effective_from: string | null
  basis: 'mpc_decision' | 'unknown_date'
  previous_ppb: number
  last_week_before: string
  first_week_at_rate: string
  evidence: unknown
}
export interface RateUndated {
  change: RateChange
  resolved_by: number | null
}
export interface RateImportSummary {
  sha256: { changes: string | null; observations: string | null }
  newest_week: { week_ended: string; rate_ppb: number } | null
  entered: unknown[]
}
export interface RateImportRun extends JobEnded {
  job_id: string
  summary: RateImportSummary | null
}
export interface RateImportBrief {
  configured: boolean
  last: RateImportRun | null
  folder_changed: boolean | null
  open: number
}
export interface RateWeekRead {
  week_ended: string
  rbi_ppb: number
  row: RateRowInForce | null
  read_ts: number
}
export interface RateCheck {
  answer: 'same' | 'different' | 'not_checked' | 'no_rate'
  in_force: RateRowInForce | null
  week: RateWeekRead | null
}
export interface RateImportState extends RateImportBrief {
  waiting: boolean
  agree: number[]
  disagreements: RateDisagreement[]
  undated: RateUndated[]
  check: RateCheck
}
export interface McpClientRow {
  id: string
  name: string
  user: UserName
  client_id: string
  created_ts: number
  created_by: UserName
  last_used_ts: number | null
  last_address: string | null
  calls_24h: number
  revoked_ts: number | null
  last_refused?: { ts: number; reason: string } | null
}
export interface McpClients extends Page<McpClientRow> {
  configured: boolean
  enabled: boolean
  most: number | null
  active: number
}
export interface NewMcpClient {
  name: string
  user_id: string
  client_id: string
}
