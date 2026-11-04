import type { Problem } from '../types'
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
  first_expiry: string
  lot_size: number
  file_lot_size: number
}
