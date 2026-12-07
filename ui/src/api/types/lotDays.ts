export interface LotDayFile {
  file: string
  sha256: string | null
  lots: number
  read_ts: number
  error: string | null
}
export type LotSource = 'nse' | 'dhan'
export interface CoveredDay {
  date: string
  market_day: boolean
  nse: LotDayFile | null
  dhan: LotDayFile | null
  stands: LotSource | null
  disagreements: number
}
export interface DayLot {
  underlying: string
  instrument_kind: string
  expiry_date: string | null
  lot_size: number | null
  source: LotSource | null
  nse_lot: number | null
  nse_date: string | null
  dhan_lot: number | null
  disagrees: boolean
}
export interface LotDownloadSummary {
  file_date?: string
  lots?: number
  added?: number
  corrected?: number
  unchanged?: number
  disagreements?: number
  kept?: string | null
  kept_error?: string | null
}
export interface LotDownload {
  job_id: string
  date: string | null
  status: string
  created_ts: number
  started_ts: number | null
  finished_ts: number | null
  error: string | null
  summary: LotDownloadSummary | null
}
