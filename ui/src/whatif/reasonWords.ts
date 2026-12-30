import type { Missing, WhatIfReason } from '../api/types/whatif'

export const NO_PICTURE_WORDS = {
  few_past_days: 'too few past days are like it to draw from',
  no_past_run: 'no past day like it holds every minute that is to be drawn',
  no_vix: 'India VIX is not known at that minute',
  no_chain: 'no option prices are held for that minute',
  no_minute: 'no minute of the day has ended there, or none is left after it',
  another_day: 'its prices are those of another day',
  not_drawn: 'drawing it failed',
  minutes_missing: 'too many of the minutes before it are missing',
} as const

const WORDS: Partial<Record<WhatIfReason, string>> = {
  ...NO_PICTURE_WORDS,
  no_smile: 'no option around the index traded at this minute',
  no_index: 'the index has no price at this minute',
  no_price: 'the rule finds no price for it',
  no_day_measured: 'no past day measured it',
  no_rule: 'no rule is installed for it',
  no_past: "the past's minutes are not all there",
  no_volatility: 'India VIX is not known',
  too_late: 'too little of the day is left',
  halted: 'trading is halted there',
  a_path_without_a_price: 'one path at least has no price there',
  not_measured_so_far_ahead: 'the rule was not measured so far ahead',
  not_opened_yet: 'those days are kept unseen until the tool has been tested on them',
  not_reached_yet: 'the replay has not gone further yet',
  not_traded_since_the_move_began: 'it has not traded since the fast move began',
  prices_not_passed: "the rule's prices have not passed their test",
  not_judged_yet: 'it has not been held against past days yet',
  paths_not_judged_yet: 'the paths have not been held against past days yet',
  past_the_expiry: 'the next hour of trading goes beyond the expiry',
  under_30_minutes_left: 'under 30 minutes are left, and nothing was measured for so short a time',
  a_traded_price: 'real prices are trades, so no spread stands beside them',
  it_traded: 'it is a price that traded',
  no_range: 'a number of the rule has no range',
  not_traded: 'it did not trade in that minute',
  one_with_time: 'after 15:00 of an expiry day it stands in one with time',
  out_of_reach: 'it lies further than 3% from the market',
  at_every_level: 'it is worth more than that at every level',
  less_than_it_pays_at_once: 'it pays more than that at once',
  no_volatility_fits: 'no volatility gives that price',
  level_not_judged_yet: 'the level has not been held against past days yet',
  level_not_good_enough: 'on past days the level was not close enough',
  part_of_the_settlement_is_known: 'in the last half hour part of the settlement is known',
}

export function reasonWords(reason: WhatIfReason | undefined) {
  return reason === undefined ? 'the answer gives no reason' : (WORDS[reason] ?? reason.replaceAll('_', ' '))
}

export function whyMissing(missing: Missing, field: string) {
  return reasonWords(missing[field])
}
