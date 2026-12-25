import type { SplitRatio } from '../../format/splits'

export type ToDo =
  | { kind: 'split_to_confirm'; split: SplitRatio }
  | { kind: 'lot_rise'; symbol: string; day: string; was: number; lot: number }
  | { kind: 'holidays_missing'; year: number; exchanges: string[] }
  | { kind: 'rate_change_undated'; rate_ppb: number; last_week_before: string; first_week_at_rate: string }
  | { kind: 'charges_to_check'; from: string }
