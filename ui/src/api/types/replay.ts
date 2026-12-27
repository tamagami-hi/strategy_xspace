import type { SpecialSessions } from './adjustments'
import type { ErrorEnvelope, Metric, MetricKey, RunDetail } from '../types'
import type { BookAlert, ManualBook } from './book'
import type { Unknowns } from './unknowns'
import type { DataMode, RunCandles, RunFillModel } from './runs'
import type { WhatIfSetting, WhatIfState } from './whatif'

export type Gap = [number, number]
export type ReplaySpeed = 1 | 2 | 5 | 10 | 30 | 60

export type DaySource = 'seconds' | 'candles'
export interface ReplayGrid {
  first_ts: number
  last_ts: number
  seconds: number
  gaps: Gap[]
  step_seconds?: number
}
export interface ReplayStrategy {
  strategy_id: string
  strategy_version: number
  fill_model: RunFillModel
  fill_delay_seconds: number | null
  capital_paise: number | null
  brokerage_plan_id?: number
  include_untrusted_days?: boolean
  special_sessions?: SpecialSessions
  bar_timeframe?: string
  candles?: RunCandles
}
export interface NewReplay {
  date: string
  underlying: string
  strategy?: ReplayStrategy
  source?: 'candles' | 'live'
  run_id?: string
}
export interface ReplayChain {
  expiry: string
  strikes: number[]
}
export interface CandleFuture {
  expiry: string
  symbol: string
}
export interface CandleFiles {
  files: string[]
  refused_frames: Record<string, number>
  no_chain: string | null
  no_spot?: string | null
  futures?: CandleFuture[]
  no_futures?: string | null
  share_prices?: string
}
export interface ReplayOpened {
  replay_id: string
  grid: ReplayGrid
  chain: ReplayChain | null
  closed_replay_id?: string | null
  source?: 'candles' | 'live'
  candles?: CandleFiles
  live?: LiveOpened
  run_day?: RunDay
}
export interface LiveOpened {
  snapshot: boolean
  what_if: WhatIfSetting | null
}
export interface RunDay {
  run_id: string
  held: boolean
  data_source: 'store' | 'archive' | 'candles' | null
}
export interface ReplayPosition {
  leg: number
  key: string
  qty: number
  avg_paise: number | null
  ltp_paise: number | null
  pnl_paise: number | null
}
export interface ClosedTrade {
  leg: number
  key: string
  qty: number
  entry_ts: number
  entry_paise: number
  exit_ts: number | null
  exit_paise: number | null
  reason: string
  pnl_paise: number | null
}
export interface ReplayPnl {
  realised_paise: number | null
  unrealised_paise: number | null
  charges_paise: number | null
  slippage_paise: number | null
  slippage_pct_paise: number | null
  brokerage_at_least?: boolean
}
export interface ReplayState {
  ts: number
  speed: ReplaySpeed
  playing: boolean
  spot_paise: number | null
  vix_x100: number | null
  positions: ReplayPosition[]
  closed: ClosedTrade[]
  pnl: ReplayPnl | null
  book?: ManualBook | null
  alerts?: BookAlert[] | null
  chain_version: number
  what_if?: WhatIfState | null
}
export interface MarginCause {
  code: string
  words: string
}
export interface ReplayMargin {
  ts: number
  margin_paise: number | null
  span_paise: number | null
  elm_paise: number | null
  premium_paise: number | null
  next_ts: number | null
  files: string[]
  prior_eod: boolean
  partial: boolean
  excludes: 'delivery_margin' | null
  unknown: MarginCause[]
}
export interface ReplayFill {
  ts: number
  leg: number
  key: string
  side: 'buy' | 'sell'
  qty: number
  price_paise: number
  reason: string
  decision_ts?: number
}
export interface ReplayEvent {
  ts: number
  kind: string
  leg: number | null
  key: string | null
  detail: string
}
export interface ReplayGapEvent {
  from_ts: number
  to_ts: number
}
export type ReplaySummary = Partial<Record<MetricKey, Metric>> & { labels?: string[] }
export interface ReplayTraded {
  net_pnl_paise: number | null
  gross_pnl_paise: number | null
  charges_paise: number | null
  trades: number | null
  labels?: string[]
}
export interface VixSetting {
  op: 'above' | 'below'
  value_x100: number
  at: 'entry' | 'day_open'
  origin?: string | null
}
export type LeftOutBy =
  | { filter: 'excluded_dates'; day: string; setting: string[] }
  | { filter: 'dte'; day: number | null; setting: number[] }
  | { filter: 'weekdays'; day: string; setting: string[] }
  | { filter: 'vix'; day: number | null; setting: VixSetting }
  | { filter: 'regimes'; day: Record<string, string>; setting: Record<string, string[]> }
export interface ReplayEnd {
  summary: ReplaySummary
  unknown?: Unknowns
  traded?: ReplayTraded
  traded_unknown?: Unknowns
  left_out_by?: LeftOutBy[]
}
export type ReplayError = ErrorEnvelope['error']
export type ReplayControl =
  | { action: 'play' | 'pause' }
  | { action: 'seek'; ts: number }
  | { action: 'speed'; speed: ReplaySpeed }
  | { action: 'step'; seconds: number }

export type { CandleDay, CandleDays, MarketDay, MarketDays } from './market'
export type InstrumentKind = 'IDX' | 'EQ' | 'FUT' | 'OPT' | 'SFUT' | 'SOPT'
export type KeyExchange = 'NSE' | 'BSE' | 'NFO' | 'BFO'
export interface Instrument {
  key: string
  kind: InstrumentKind
  exchange: KeyExchange
  underlying: string | null
  expiry: string | null
  strike_paise: number | null
  option_type: string | null
  first_date: string | null
  last_date: string | null
}
export interface SeriesRow {
  ts: number
  [field: string]: number | null
}
export interface SeriesReply {
  rows: SeriesRow[]
  gaps: Gap[]
}
export interface RunToAttach extends RunDetail {
  data_mode?: DataMode
  bar_timeframe?: string | null
  candles?: RunCandles | null
  fill_model: RunFillModel
  fill_delay_seconds: number
  capital_paise: number | null
  brokerage_plan_id?: number | null
  include_untrusted_days: boolean
}
export type LevelChartRef =
  | { type: 'leg'; leg: number }
  | { type: 'strategy_mtm' }
  | { type: 'condition'; key: string }
  | { type: 'spot' | 'vix' | 'atm_straddle' | 'atm_iv' }
  | { type: 'straddle'; strike_paise: number }
  | { type: 'option' | 'option_iv'; side: 'CE' | 'PE'; strike_paise: number | null }
  | { type: 'future'; slot: 'current' | 'mid' | 'far' }
export type LevelUnit = 'paise' | 'number' | 'fraction' | 'bool'
export interface LevelDef {
  key: string
  role: string
  unit: LevelUnit
  chart: LevelChartRef
  label: string
  condition: string | null
  part: number | null
  clock: 'step' | 'second' | 'bars' | 'constant' | 'changes'
}
export interface LevelStepRow {
  ts: number
  key: string
  value: number | null
}
export interface LevelMarkRow {
  ts: number
  kind: 'entry' | 'spent' | 'exit' | 'breakout'
  side?: number | 'high' | 'low'
  index?: number
  legs?: number[]
  spent?: string
}
export interface ReplayLevels {
  from_start: boolean
  rewound_to_ts?: number
  defs?: LevelDef[]
  from_ts: number | null
  after: number[]
  lines: Record<string, (number | null)[]>
  changes?: Record<string, [number, number][]>
  steps: LevelStepRow[]
  marks: LevelMarkRow[]
}
