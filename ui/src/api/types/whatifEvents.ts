export type EventKind =
  | 'budget'
  | 'policy'
  | 'election'
  | 'large_gap'
  | 'monthly_expiry'
  | 'last_hour_of_expiry'
  | 'last_half_hour_of_expiry'
  | 'few_days'
  | 'halt'
export type EventReason =
  | 'minute_not_entered'
  | 'no_earlier_day'
  | 'fewer_than_three_days'
  | 'no_stretch_left'
  | 'the_paths_are_made_of_them'
  | 'nothing_is_drawn_after'

export interface EventStretch {
  by: 'quarter_hour' | 'hour' | 'close'
  from_ts: number
  to_ts: number
  drawn_percent: number | null
  days: number
  further: number
  middle_times: number | null
  furthest_times: number | null
}

export interface EarlierDay {
  day: string
  at_ts: number | null
  words: string | null
  percent: number | null
  went: readonly ({ percent: number; times: number | null } | null)[]
}

export interface Explained {
  kind: EventKind
  at_ts: number | null
  is_monthly: boolean | null
  gap: { percent: number; times_usual: number } | null
  earlier: { days: number; not_read: number; without_a_minute: number }
  drawn_from: { days: number; such: number } | null
  quarter_hour: { days: number; middle_percent: number | null; furthest_percent: number | null } | null
  stretches: readonly EventStretch[]
  days: readonly EarlierDay[]
  missing: Readonly<Partial<Record<'at_ts' | 'days' | 'stretches' | 'middle_times', EventReason>>>
}
