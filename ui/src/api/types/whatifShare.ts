import type { WhatIfPaise } from './whatif'

export type ShareRefusedReason = 'not_tested' | 'too_late' | 'no_weight' | 'no_prices' | 'too_few_hours' | 'no_vix' | 'beyond_tested'

export interface ShareMover {
  of: string
  weight_percent: number | null
  usual_hour_percent: number | null
  furthest_percent: number | null
  prices_until: string | null
  days_without_prices: number | null
  refused: ShareRefusedReason | null
}

export interface AfterTheHour<Level> {
  p5: Level
  p25: Level
  p50: Level
  p75: Level
  p95: Level
}

export interface ShareHour {
  of: string
  percent: number
  usual_hours: number | null
  alone_percent: number | null
  paths: number | null
  of_paths: number
  missing: ShareRefusedReason | null
  levels: (AfterTheHour<readonly WhatIfPaise[]> & { minutes: readonly number[] }) | null
  without: AfterTheHour<WhatIfPaise> | null
}

export interface ShareAnswer {
  version: number
  minute_ts: number
  ends_ts: number
  movers: readonly ShareMover[]
  asked: ShareHour | null
}
