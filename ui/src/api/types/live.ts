import type { WhatIfRefusedReason } from './whatifReasons'

export type LiveStateName = 'off' | 'no_session' | 'waiting' | 'live' | 'stopped' | 'closed'
export type LiveWait = 'token' | 'list' | 'line' | 'open'

export interface LiveUnderlying {
  underlying: string
  expiry: string | null
  minutes: number
  missing_minutes: readonly number[]
  refused: WhatIfRefusedReason | null
}

export interface LiveWarning {
  name: string
  of: string
}

export interface LivePrices {
  same: number
  within_one_tick: number
  within_five_ticks: number
  beyond: number
  on_one_side_only: number
  largest: { of: 'index' | 'india_vix' | 'call' | 'put'; strike_paise: number | null; minute_ts: number; live_x100: number; archive_x100: number } | null
}

export interface LiveCompared {
  minutes_compared: number
  minutes_differ: number
  prices: LivePrices | null
}

export interface LiveSnapshot {
  underlying: string
  date: string
  minute_ts: number
  archive: LiveCompared | null
}

export interface LiveStatus {
  now_ts: number
  date: string
  state: LiveStateName
  opens_ts: number | null
  closes_ts: number | null
  missing_settings: readonly string[]
  unusable_settings: readonly { name: string; why: string }[]
  waiting_for: LiveWait | null
  expected_ts: number | null
  reason: string | null
  since_ts: number | null
  last_price: { ts: number; from: 'line' | 'file' } | null
  underlyings: readonly LiveUnderlying[]
  snapshots: readonly LiveSnapshot[]
  warnings: readonly LiveWarning[]
}

export interface LiveQuote {
  price_paise: number | null
  heard_ts: number | null
  missing: 'not_traded_today' | 'no_price_yet' | null
}

export interface LiveStrike {
  strike_paise: number
  ce: LiveQuote | null
  pe: LiveQuote | null
}

export interface LiveChain {
  underlying: string
  now_ts: number
  ts: number | null
  from: 'line' | 'file' | null
  expiry: string | null
  index_paise: number | null
  vix_x100: number | null
  at_the_money_paise: number | null
  strikes: readonly LiveStrike[]
}
