import type { ErrorEnvelope, FillModel, Metric, MetricKey, RunDetail } from '../types'
import type { Unknowns } from './unknowns'

export type Gap = [number, number]
export type ReplaySpeed = 1 | 2 | 5 | 10 | 30 | 60
export type Timeframe = '1m' | '3m' | '5m' | '15m'

export interface ReplayGrid {
  first_ts: number
  last_ts: number
  seconds: number
  gaps: Gap[]
}
export interface ReplayStrategy {
  strategy_id: string
  strategy_version: number
  fill_model: FillModel
  fill_delay_seconds: number | null
  capital_paise: number | null
  brokerage_plan_id?: number
}
export interface NewReplay {
  date: string
  underlying: string
  strategy?: ReplayStrategy
}
export interface ReplayOpened {
  replay_id: string
  grid: ReplayGrid
  closed_replay_id?: string | null
}
export interface ChartPoint {
  ts: number
  price_paise: number | null
}
export interface ReplayPosition {
  leg: number
  security_id: number
  qty: number
  avg_paise: number | null
  ltp_paise: number | null
  pnl_paise: number | null
}
export interface ReplayPnl {
  realised_paise: number | null
  unrealised_paise: number | null
  charges_paise: number | null
  slippage_paise: number | null
  slippage_pct_paise: number | null
}
export interface ReplayState {
  ts: number
  speed: ReplaySpeed
  playing: boolean
  spot_paise: number | null
  vix_x100: number | null
  chart_points: ChartPoint[]
  positions: ReplayPosition[]
  pnl: ReplayPnl | null
  chain_version: number
}
export interface ReplayFill {
  ts: number
  leg: number
  security_id: number
  side: 'buy' | 'sell'
  qty: number
  price_paise: number
  reason: string
}
export interface ReplayEvent {
  ts: number
  kind: string
  detail: string
}
export interface ReplayGapEvent {
  from_ts: number
  to_ts: number
}
export type ReplaySummary = Partial<Record<MetricKey, Metric>> & { labels?: string[] }
export interface ReplayEnd {
  summary: ReplaySummary
  unknown?: Unknowns
}
export type ReplayError = ErrorEnvelope['error']
export type ReplayControl =
  | { action: 'play' | 'pause' }
  | { action: 'seek'; ts: number }
  | { action: 'speed'; speed: ReplaySpeed }
  | { action: 'step'; seconds: number }

export interface MarketDay {
  date: string
  in_store: boolean
  seconds: number | null
  expiry: string | null
  schema_version: number
  axis_trusted: boolean
}
export interface MarketDays {
  days: MarketDay[]
}
export interface Instrument {
  security_id: number
  key: string
  kind: 'IDX' | 'EQ' | 'FUT' | 'OPT'
  underlying: string | null
  expiry: string | null
  strike_paise: number | null
  option_type: string | null
  first_date: string
  last_date: string
}
export interface SeriesRow {
  ts: number
  [field: string]: number | null
}
export interface SeriesReply {
  rows: SeriesRow[]
  gaps: Gap[]
}
export interface BarRow {
  ts: number
  open_paise: number
  high_paise: number
  low_paise: number
  close_paise: number
  volume: number
  partial: boolean
  gapped: boolean
}
export interface BarsReply {
  source: string
  bars: BarRow[]
}
export interface RunToAttach extends RunDetail {
  fill_model: FillModel
  fill_delay_seconds: number
  capital_paise: number | null
  brokerage_plan_id?: number | null
}
