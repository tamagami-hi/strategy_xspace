import type { Explained } from './whatifEvents'

export type WhatIfPaise = number | null
export type PathLineName = 'lower' | 'normal' | 'upper' | 'added'
export type WhatIfLineName = PathLineName | 'real'
export type DayRefusedReason = 'before_the_rule' | 'locked' | 'other_expiry' | 'unread'
export type WhatIfRefusedReason =
  | DayRefusedReason
  | 'no_rule'
  | 'no_smile'
  | 'no_index'
  | 'too_late'
  | 'line_out_of_reach'
  | 'day_after_the_start'
  | 'few_past_days'
  | 'no_past_run'
  | 'no_vix'
  | 'no_chain'
  | 'no_minute'
  | 'another_day'
  | 'not_drawn'
export type WhatIfReason =
  | WhatIfRefusedReason
  | 'day_before_not_held'
  | 'not_built_yet'
  | 'not_judged_yet'
  | 'too_early'
  | 'no_path_is_near'
  | 'not_opened_yet'
  | 'paths_not_judged_yet'
  | 'prices_not_passed'
  | 'after_a_turn_not_passed'
  | 'fewer_than_100_paths'
  | 'no_such_move'
  | 'no_fast_move'
  | 'peak_not_judged_yet'
  | 'peak_failed'
  | 'not_traded_since_the_move_began'
  | 'no_price'
  | 'no_day_measured'
  | 'no_volatility'
  | 'halted'
  | 'a_path_without_a_price'
  | 'not_measured_so_far_ahead'
  | 'one_with_time'
  | 'not_reached_yet'
  | 'no_added_line'
  | 'out_of_reach'
  | 'part_of_the_settlement_is_known'
export type WhatIfWarning =
  | 'not_judged_yet'
  | 'group_not_trusted'
  | 'few_days'
  | 'few_fast_days'
  | 'budget_day'
  | 'rbi_day'
  | 'election_day'
  | 'events_not_entered'
  | 'last_hour_of_expiry'
  | 'last_half_hour_of_expiry'
  | 'monthly_expiry'
  | 'line_is_pushed'
  | 'named_day'
export type Missing = Readonly<Partial<Record<string, WhatIfReason>>>
export type Trusted = boolean | null
export type VixGroupName = 'calm' | 'middle' | 'nervous'

export interface VixGroup {
  group: VixGroupName
  trusted: Trusted
  reason?: WhatIfReason
}

export interface WhatIfRule {
  version: number
  form: string
  form_words: string
  made_on: string
  years: readonly number[]
  bends: boolean
}

export interface WhatIfOffer {
  underlying: string
  rule: WhatIfRule | null
  first_day: string | null
  days: { minutes: readonly string[]; seconds: readonly string[] }
  expiry_days: readonly string[]
  refused: readonly { day: string; reason: DayRefusedReason }[]
  starts: { first: string; every_minutes: number; last: string }
  vix_groups: readonly (VixGroup & { below_x100: number | null })[]
  marks: {
    paths: Trusted
    prices: Trusted
    after_a_turn: Trusted
    after_a_fast_move: Trusted
    time_alone: readonly { days_left: number; from: string; to: string; trusted: Trusted }[]
  }
  named_days: readonly { day: string; words: string; reason?: DayRefusedReason }[]
  events_entered: Readonly<Record<string, boolean>>
  watch: { since: string; days: number; closed_outside: number; reason?: WhatIfReason }
  spreads: { days: { fast_fall: number; fast_rise: number } } | null
  lot_sizes: readonly { from: string; units: number }[]
  missing?: Missing
}

export type AddedLine =
  | { kind: 'ordinary'; which: number }
  | { kind: 'target'; level_paise: number; at_ts: number }
  | { kind: 'move'; percent: number }
  | { kind: 'day'; date: string; sized: boolean; gap: boolean }

export interface WhatIfAsked {
  seed?: number
  line?: AddedLine | null
}

export interface RuleNumber {
  name: string
  value: number
  from: number | null
  to: number | null
}

export interface WhatIfSetting {
  version: number
  seed: number
  rule_version: number
  line: AddedLine | null
  line_reached_by_paths: number | null
  start_ts: number
  minute_ts: number
  day: string
  expiry: string
  days_left: number
  closes_ts: number
  vix_x100: number | null
  vix_group: VixGroup | null
  past_days: { alike: number; by_run: readonly { from_ts: number; to_ts: number; days: number }[]; few: boolean }
  events: readonly { day: string; kind: string; words: string }[]
  strikes: { at_the_money_paise: WhatIfPaise; step_paise: WhatIfPaise; lowest_traded_paise: WhatIfPaise; highest_traded_paise: WhatIfPaise }
  rests_on: { days: number | null; numbers: readonly RuleNumber[] }
  warnings: readonly WhatIfWarning[]
}

export interface WhatIfNear {
  ts: number
  below: number
  path: number
}

export interface WhatIfState {
  version: number
  minute_ts: number | null
  left_out: number
  waiting: boolean
  refused: { reason: WhatIfRefusedReason; ts: number } | null
  near: WhatIfNear | null
}

export interface PathEdges {
  lower: readonly WhatIfPaise[]
  upper: readonly WhatIfPaise[]
}

export interface PathLine {
  line: PathLineName
  values: readonly WhatIfPaise[]
}

export interface CountGrid {
  from: number
  step: number
  counts: readonly (readonly number[])[]
  beyond: readonly (readonly [under: number, over: number])[]
}

export type PivotName = 'S3' | 'S2' | 'S1' | 'low' | 'close' | 'central_lower' | 'P' | 'central_upper' | 'high' | 'R1' | 'R2' | 'R3'

export interface PivotLevels {
  session: string
  levels: readonly { name: PivotName; paise: WhatIfPaise; passed: boolean | null; reached_by: number | null }[]
  missing: Missing
}

export interface PaiseAt {
  paise: WhatIfPaise
  ts: number | null
}

export interface LineTable {
  line: PathLineName
  start_paise: WhatIfPaise
  close_paise: WhatIfPaise
  change_percent: number | null
  lowest: PaiseAt
  highest: PaiseAt
  largest_within_an_hour_paise: WhatIfPaise
  straddle: { start_paise: WhatIfPaise; close_paise: WhatIfPaise; lowest: PaiseAt; highest: PaiseAt } | null
}

export interface PictureChart {
  of: string
  edges: PathEdges
  middle: readonly WhatIfPaise[]
  lines: readonly (PathLine | null)[]
  grid: CountGrid
  beyond_traded_strikes: boolean
  without_a_price: number
  pivots: PivotLevels | null
  tables?: readonly LineTable[]
  ranked?: readonly (readonly WhatIfPaise[])[] | null
  missing: Missing
}

export interface MiddleOf90 {
  middle_paise: WhatIfPaise
  from_paise: WhatIfPaise
  to_paise: WhatIfPaise
}

export type TurnWay = 'down_and_up' | 'up_and_down'

export interface TurnPremium {
  contract: string
  turns: TurnWay
  now_paise: WhatIfPaise
  at_the_turn: MiddleOf90
  at_the_end: MiddleOf90
}

export interface TurnedPaths {
  count: number
  of: number
  turn_ts: { middle_ts: number; from_ts: number; to_ts: number } | null
}

export interface WhatIfTurns {
  until_ts: number
  least_leg_percent: number
  on_the_paths: { down_and_up: TurnedPaths; up_and_down: TurnedPaths; either_way: number }
  on_past_days: { down_and_up: { count: number; of: number }; up_and_down: { count: number; of: number }; either_way: number }
  moves_beside_a_usual_day?: { on_the_paths: number | null; on_past_days: number | null } | null
  premiums: readonly TurnPremium[] | null
  missing: Missing
}

export interface RankedPath {
  rank: number
  path: number
  score: number
}

export interface RankedPaths {
  form: string
  since_ts: number
  scored_ts: number | null
  passed: Trusted
  one_is_near: boolean | null
  missing: Missing
  closest: readonly RankedPath[]
}

export interface KeptPicture {
  version: number
  since_ts: number
}

export interface PictureAnswer {
  version: number
  minute_ts: number
  closes_ts: number
  step_ms: number
  minutes: number
  paths: number
  charts: readonly PictureChart[]
  first: ({ minute_ts: number } & PathEdges) | null
  ago: { after_ms: number; from_ts: number | null } & PathEdges
  expected: { options_percent: number | null; half_of_the_paths_percent: number | null; further_apart_than_95_of_100_days: boolean | null }
  halted: { paths: number; from_ts: number | null }
  turns: WhatIfTurns | null
  explained?: readonly Explained[] | null
  ranked?: RankedPaths | null
  missing?: Missing
}

export interface ChainPrice {
  price_paise: WhatIfPaise
  spread_paise: WhatIfPaise
  spread_days: number | null
  at_the_start_paise: WhatIfPaise
  iv: number | null
  beyond_traded_strikes: boolean
  missing: Missing
}

export interface ChainAnswer {
  version: number
  line: WhatIfLineName
  ts: number
  spot_paise: WhatIfPaise
  at_the_money_paise: WhatIfPaise
  strikes: readonly { strike_paise: number; ce: ChainPrice; pe: ChainPrice }[]
}

export type Force = 'index_paise' | 'time_paise' | 'volatility_paise' | 'smile_paise' | 'futures_gap_paise'
export type ForcesByTheMinute = Readonly<Record<Force, readonly WhatIfPaise[]>>
export type ByLine<Value> = Readonly<Record<WhatIfLineName, Value | null>>

export interface WhyMoved {
  from_paise: WhatIfPaise
  to_paise: WhatIfPaise
  index_paise: WhatIfPaise
  index_beyond_delta_paise?: WhatIfPaise
  time_paise: WhatIfPaise
  volatility_paise: WhatIfPaise
  smile_paise: WhatIfPaise
  futures_gap_paise: WhatIfPaise
  left_over_paise: WhatIfPaise
  by_the_minute: ForcesByTheMinute | null
}

export type HorizonName = 'minutes' | 'three' | 'close' | 'next_morning' | 'expiry'

export interface Horizon {
  by: HorizonName
  by_ts: number
}

export interface TimeAlone {
  ts: number
  price_paise: WhatIfPaise
  worth_now_paise: WhatIfPaise
  time_value_paise: WhatIfPaise
  takes: readonly (Horizon & { paise: WhatIfPaise })[]
  makes_good: readonly (Horizon & { up_paise: WhatIfPaise; down_paise: WhatIfPaise })[]
  if_nothing_moves: readonly WhatIfPaise[]
  part_so_far: ByLine<number>
  trusted: Trusted
  missing: Missing
}

export interface GreeksAt {
  spot_paise: WhatIfPaise
  price_paise: WhatIfPaise
  iv: number | null
  delta: number | null
  gamma: number | null
  theta_next_hour_paise: WhatIfPaise
  vega_a_point_paise: WhatIfPaise
  one_strike_up_paise: WhatIfPaise
  one_strike_down_paise: WhatIfPaise
  one_strike_up_with_the_smile_paise: WhatIfPaise
  one_strike_down_with_the_smile_paise: WhatIfPaise
  missing: Missing
}

export interface WorthAtTheLevel {
  by_ts: number
  paise: WhatIfPaise
  taken_paise: WhatIfPaise
}

export interface PeakSince {
  since_ts: number
  way: 'fall' | 'rise'
  highest: { paise: WhatIfPaise; ts: number; spot_paise: WhatIfPaise }
  days_highest: PaiseAt
  level_to_see_it_again_paise: WhatIfPaise
  moves_still_paise: WhatIfPaise
  measured_as_far_percent: number
  went: { index_paise: WhatIfPaise; time_paise: WhatIfPaise; cooled_paise: WhatIfPaise } | null
  worth_at_the_peak_s_level?: readonly WorthAtTheLevel[] | null
  missing: Missing
}

export interface SmilePoint {
  strike_paise: number
  iv: number | null
}

export interface ReadingAnswer {
  version: number
  line: WhatIfLineName
  ts: number
  contract: string
  lot_units: number | null
  why: WhyMoved | null
  time: TimeAlone | null
  greeks: { picture: GreeksAt | null; lines: ByLine<GreeksAt>; missing: Missing } | null
  peak: PeakSince | null
  smile?: { start: readonly SmilePoint[] | null; there: readonly SmilePoint[] | null } | null
  priced_in: { priced_percent: number | null; moved_percent: number | null; times: number | null } | null
  table: {
    index_percent: readonly number[]
    volatility_times: readonly number[]
    paise: readonly (readonly WhatIfPaise[])[]
    beyond_traded_strikes?: readonly (readonly boolean[])[]
  } | null
  range: { by_the_rule_s_range_paise: readonly [WhatIfPaise, WhatIfPaise] | null } | null
  missing: Missing
}
