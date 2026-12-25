export type BookKind = 'CE' | 'PE' | 'FUT'
export type BookSide = 'buy' | 'sell'
export interface BookInstrument {
  key: string | null
  underlying: string
  kind: BookKind
  expiry: string
  strike_paise: number | null
}
export type ExitReason = 'manual' | 'stop' | 'target' | 'trail'
export interface BookExit {
  ts: number
  lots: number
  quantity: number
  price_paise: number
  realised_paise: number | null
  reason?: ExitReason
}
export type LevelAsked =
  | { type: 'pct'; value: number }
  | { type: 'points'; value_paise: number }
  | { type: 'underlying'; value_paise: number }
  | { type: 'delta'; value: number }
export type StepAsked = { type: 'pct'; value: number } | { type: 'points'; value_paise: number } | { type: 'underlying'; value_paise: number }
export interface LockAsked {
  lock_at_paise: number
  lock_profit_paise: number
  trail_every_paise: number
  trail_by_paise: number
}
export type ReentryOn = 'stop_loss' | 'target' | 'both'
export type ReentryType = 're_asap' | 're_asap_reverse' | 're_cost' | 're_cost_reverse'
export interface LegRulesAsked {
  risk: {
    stop_loss: LevelAsked | null
    target: LevelAsked | null
    trailing: { x: StepAsked; y: StepAsked } | null
    timed_trailing: { start_after: string } | null
    lock_and_trail: LockAsked | null
    check_on: { type: 'ltp' }
  }
  reentry: { on: ReentryOn; type: ReentryType; max_count: number } | null
}
export interface LegRuleEvent {
  ts: number
  kind: 'exit' | 'exit_awaits_price' | 'reentry' | 'refused'
  leg?: number
  reason?: string
  spot_paise?: number | null
  price_paise?: number
  side?: BookSide
  code?: string
  words?: string
}
export interface LegRuleState {
  leg: number | null
  stop_paise: number | null
  stop_underlying_paise: number | null
  stop_delta: number | null
  target_paise: number | null
  target_underlying_paise: number | null
  target_delta: number | null
  waiting: string | null
  reentries: number
  reentries_left: number | null
  events: LegRuleEvent[]
}
export interface LegReading {
  acted_ts: number | null
  close_ts: number | null
}
export interface LegReadings {
  stop: LegReading
  target: LegReading
}
export interface BookLeg {
  id: number
  instrument: BookInstrument
  key: string
  side: BookSide
  lots: number
  entered_lots: number
  lot_size: number
  lot_size_verified: boolean
  quantity: number
  entry_paise: number
  entry_ts: number
  ltp_paise: number | null
  mtm_paise: number | null
  exits: BookExit[]
  realised_paise: number | null
  made_by?: { leg: number; reentry: number } | null
  risk?: LegRulesAsked | null
  rules?: LegRuleState | null
  readings?: LegReadings | null
}
export interface BookRefused {
  ts: number
  instrument: BookInstrument
  side: BookSide
  lots: number
  code: string
  words: string
}
export interface BookChargesShown {
  plan_id: number | null
  plan: string | null
  charges_paise: number | null
  net_paise: number | null
  unknown: string[]
  unverified: boolean
  brokerage_at_least?: boolean
}
export interface ManualBook {
  ts: number
  legs: BookLeg[]
  realised_paise: number | null
  unrealised_paise: number | null
  total_paise: number | null
  refused: BookRefused[]
  charges: BookChargesShown | null
  stand_ins?: string[]
}
export interface ChargesAsked {
  on: boolean
  brokerage_plan_id?: number
}
export interface OrderAsked {
  instrument: { kind: BookKind; expiry: string; strike_paise?: number }
  side: BookSide
  lots: number
  ts?: number
  key?: string
}
export interface OrderFilled {
  ts: number
  price_ts: number
  price_age_seconds: number
  price_warning: string | null
  instrument: BookInstrument
  key: string
  side: BookSide
  lots: number
  quantity: number
  price_paise: number
  closed: { leg: number; lots: number; realised_paise: number | null }[]
  opened_leg: number | null
  book: ManualBook
  repeated?: boolean
}
export type AlertWatching = 'rising' | 'falling'
export type AlertCrosses = 'above' | 'below'
export type PaiseAlertKind = 'target' | 'stop_loss' | 'underlying'
export type AlertKind = PaiseAlertKind | 'delta'
interface AlertBase {
  id: number
  set_ts: number
  watching: AlertWatching | null
  crosses?: AlertCrosses
  fired_ts: number | null
}
export interface PaiseAlert extends AlertBase {
  kind: PaiseAlertKind
  level_paise: number
  fired_paise: number | null
}
export interface DeltaAlert extends AlertBase {
  kind: 'delta'
  level: number
  fired_delta: number | null
}
export type BookAlert = PaiseAlert | DeltaAlert
export type AlertAsked =
  | { kind: 'target' | 'stop_loss'; level_paise: number }
  | { kind: 'underlying'; level_paise: number; crosses: AlertCrosses }
  | { kind: 'delta'; level: number; crosses: AlertCrosses }
