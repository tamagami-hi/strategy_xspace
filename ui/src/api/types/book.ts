export type BookKind = 'CE' | 'PE' | 'FUT'
export type BookSide = 'buy' | 'sell'
export interface BookInstrument {
  key: string | null
  underlying: string
  kind: BookKind
  expiry: string
  strike_paise: number | null
}
export interface BookExit {
  ts: number
  lots: number
  quantity: number
  price_paise: number
  realised_paise: number | null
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
