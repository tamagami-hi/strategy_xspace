import type { SpecialSessions } from './adjustments'
import type { StrategySummary } from '../types'

export interface CopiedFrom {
  strategy_id: string
  version: number
  owner_username: string | null
}

export interface StrategyRow extends StrategySummary {
  archived: boolean
  copied_from: CopiedFrom | null
}

export interface StrategyFull {
  id: string
  name: string
  description: string | null
  latest_version: number
  archived: boolean
  created_ts: number
  updated_ts: number
  versions: { version: number; created_ts: number; underlying: string | null }[]
  copied_from: CopiedFrom | null
  owner_username: string
}

export interface StoredVersion {
  version: number
  spec: unknown
  schema_version: number
  created_ts: number
}

export interface Holdout {
  holdout_id: string
  from_date: string
  to_date: string
  locked_ts: number
  spent_ts: number | null
  spent_run_id: string | null
}

export interface HoldoutSpend {
  strategy_version: number
  name: string
  data_mode: 'per_second'
  bar_timeframe: null
  fill_model: string
  fill_delay_seconds: number | null
  capital_paise: number | null
  brokerage_plan_id: number | null
  include_untrusted_days: boolean
  special_sessions?: SpecialSessions
}
