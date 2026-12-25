import type { Traded } from './runs'

export type GreeksUnknown =
  | 'no_risk_free_rate'
  | 'unclassified'
  | 'no_session'
  | 'expired'
  | 'no_forward'
  | 'no_quote'
  | 'no_bid'
  | 'no_ask'
  | 'ask_under_bid'
  | 'under_intrinsic'
  | 'over_upper_bound'
  | 'solver'
  | 'fyers_none'
export interface ChainSide {
  key: string | null
  ltp_paise: number | null
  bid_paise: number | null
  ask_paise: number | null
  oi: number | null
  volume: number | null
  iv: number | null
  delta: number | null
  iv_computed?: boolean
  delta_computed?: boolean
  greeks_unknown?: GreeksUnknown | null
}
export interface ChainStrike {
  strike_paise: number
  ce: ChainSide | null
  pe: ChainSide | null
}
export interface Chain {
  ts: number
  spot_paise: number | null
  vix_x100: number | null
  expiry: string | null
  forward_paise: number | null
  risk_free_rate_ppb: number | null
  strikes: ChainStrike[]
  source?: 'candles'
  greeks_source?: 'fyers_or_computed'
  step_seconds?: number
}
export interface MarketDay {
  date: string
  in_store: boolean
  seconds: number | null
  expiry: string | null
  schema_version: number
  axis_trusted: boolean
  minutes?: boolean | null
}
export interface MarketDays {
  days: MarketDay[]
  minute_days?: string[] | null
  minute_expiries?: Record<string, string> | null
  minutes_unreadable?: string[] | null
}
export type SpotUnknown = 'no_cash_candle' | 'unread' | 'refused'
export interface CandleDay {
  date: string
  spot?: boolean | null
  spot_unknown?: SpotUnknown | null
  chain?: boolean
  vix?: boolean
  futures?: boolean
  expiry?: string
}
export interface CandleDays {
  source: string
  timeframe: string
  step_seconds: number
  days: CandleDay[]
  skipped: { partial: number; misnamed: number; wrong_year: number }
  unreadable: string[]
  reason: { code: string; message: string } | null
  coarse_days?: string[]
  runs_from?: Partial<Record<Traded, string | null>>
}
