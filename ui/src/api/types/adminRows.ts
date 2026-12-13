export interface RateRow {
  id: number
  effective_from: string
  rate_pct: string
  rate_ppb: number
  source: 'admin' | 'rbi_import'
  entered_by: { id: string; username: string } | null
  entered_ts: number
  verified: { by: { id: string; username: string }; ts: number } | null
  evidence: unknown
  note: string | null
}
export interface HolidayRow {
  id: number
  date: string
  exchange: 'NSE' | 'BSE'
  description: string
  source: string
  entered_by: { username: string }
  entered_ts: number
}
export interface SpecialSessionRow {
  id: number
  date: string
  exchange: 'NSE' | 'BSE'
  segment: 'fo' | 'cm'
  open: string
  close: string
  label: string
  source: string
  note: string
  entered_by: { username: string }
  entered_ts: number
}
export interface PlanRow {
  id: number
  name: string
  instrument_kind: string
  per_order_paise: number | null
  pct: string | null
  pct_ppb: number | null
  cap_paise: number | null
  effective_from: string
  source: string
  verified: boolean
  verified_ts: number | null
  note: string
}
