import type { SplitRatio } from '../../format/splits'

export interface HolidaysHeld {
  exchange: string
  held: number
  year_before: number
}

export type ToDo =
  | { kind: 'split_to_confirm'; split: SplitRatio & { id: number } }
  | { kind: 'lot_rises'; day: string; symbols: string[] }
  | { kind: 'holidays_missing'; year: number; exchanges: HolidaysHeld[] }
  | { kind: 'rate_change_undated'; rate_ppb: number; last_week_before: string; first_week_at_rate: string }
  | { kind: 'charges_to_check'; from: string; to: string; exchanges: string[] }
