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

export interface LiveSnapshot {
  underlying: string
  date: string
  minute_ts: number
  archive: { minutes_compared: number; minutes_differ: number } | null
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
