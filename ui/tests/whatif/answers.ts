import type { ErrorEnvelope } from '../../src/api/types'
import type {
  ChainAnswer,
  PeakSince,
  WhatIfAsked,
  WhatIfOffer,
  WhatIfSetting,
  WhatIfState,
} from '../../src/api/types/whatif'

export { PICTURE } from './answeredPicture'
export { READING } from './answeredReading'

export const OFFER: WhatIfOffer = {
  underlying: 'NIFTY',
  rule: {
    version: 1,
    form: 'invented',
    form_words: "a sentence of the rule's own on how it moves volatility",
    made_on: 'NIFTY',
    years: [2020, 2021, 2022, 2023, 2025, 2026],
    bends: true,
  },
  first_day: '2020-01-02',
  days: { minutes: ['2023-03-15', '2023-03-16'], seconds: ['2026-08-31'] },
  expiry_days: ['2023-03-16'],
  refused: [{ day: '2024-06-04', reason: 'locked' }, { day: '2019-05-23', reason: 'before_the_rule' }],
  starts: { first: '09:16', every_minutes: 1, last: '15:29' },
  vix_groups: [
    { group: 'calm', below_x100: 1200, trusted: null, reason: 'not_judged_yet' },
    { group: 'middle', below_x100: 2000, trusted: null, reason: 'not_judged_yet' },
    { group: 'nervous', below_x100: null, trusted: null, reason: 'not_judged_yet' },
  ],
  marks: {
    paths: null,
    prices: null,
    after_a_turn: null,
    after_a_fast_move: null,
    time_alone: [{ days_left: 1, from: '09:30', to: '12:00', trusted: true }, { days_left: 1, from: '12:00', to: '15:30', trusted: null }],
  },
  named_days: [{ day: '2020-03-23', words: 'the market halted' }, { day: '2024-06-04', words: 'election count', reason: 'locked' }],
  events_entered: { '2023': true, '2021': false },
  watch: { since: '2026-09-01', days: 0, closed_outside: 0, reason: 'not_opened_yet' },
  spreads: { days: { fast_fall: 2, fast_rise: 3 } },
  lot_sizes: [{ from: '2021-07-01', units: 50 }],
  notes: [],
  shares: false,
}

export const ASKED: WhatIfAsked = { seed: 417, line: { kind: 'target', level_paise: 2_005_000, at_ts: 1678873800000 } }

export const SETTING: WhatIfSetting = {
  version: 1,
  seed: 417,
  rule_version: 1,
  line: { kind: 'target', level_paise: 2_005_000, at_ts: 1678873800000 },
  line_reached_by_paths: 212,
  start_ts: 1678872600000,
  minute_ts: 1678872600000,
  day: '2023-03-15',
  expiry: '2023-03-16',
  days_left: 1,
  closes_ts: 1678874400000,
  vix_x100: 1372,
  vix_group: { group: 'middle', trusted: null, reason: 'not_judged_yet' },
  recorded_evening: null,
  past_days: { alike: 151, by_run: [{ from_ts: 1678872600000, to_ts: 1678874400000, days: 149, different: 118 }], few: false },
  events: [{ day: '2023-03-15', kind: 'results', words: 'made up for this example' }],
  strikes: { at_the_money_paise: 2_000_000, step_paise: 5000, lowest_traded_paise: 1_940_000, highest_traded_paise: 2_060_000 },
  rests_on: {
    days: 700,
    numbers: [
      { name: 'follows_a_fall', value: 0.5, from: 0.4, to: 0.6 },
      { name: 'follows_a_rise', value: 0.5, from: 0.4, to: 0.6 },
      { name: 'with_the_clock', value: 0.5, from: 0.4, to: 0.6 },
      { name: 'by_itself_an_hour', value: 0.5, from: 0.4, to: 0.6 },
    ],
  },
  warnings: ['not_judged_yet'],
}

export const REFUSED: ErrorEnvelope = {
  error: {
    code: 'what_if_refused',
    message: '2024-06-04 is kept unseen until the tool has been tested on it',
    details: [{ code: 'locked', words: '2024-06-04 is kept unseen until the tool has been tested on it' }],
  },
}

export const ON_CANDLES: WhatIfState = { version: 3, minute_ts: 1678872720000, left_out: 0, waiting: false, refused: null, near: null }

export const BY_THE_SECOND: WhatIfState = { version: 3, minute_ts: 1678872720000, left_out: 12, waiting: false, refused: null, near: { ts: 1678872740000, below: 80, path: 1204 } }

export const NOT_DRAWN: WhatIfState = { version: 3, minute_ts: 1678872780000, left_out: 0, waiting: false, refused: { reason: 'no_smile', ts: 1678872780000 }, near: null }

export const CHAIN: ChainAnswer = {
  version: 1,
  line: 'normal',
  ts: 1678873800000,
  spot_paise: 2_001_125,
  at_the_money_paise: 2_000_000,
  strikes: [
    {
      strike_paise: 1_995_000,
      ce: { price_paise: 10_030, spread_paise: 15, spread_days: 12, at_the_start_paise: 9755, iv: 0.128, beyond_traded_strikes: false, missing: {} },
      pe: { price_paise: 3905, spread_paise: 10, spread_days: 9, at_the_start_paise: 4300, iv: 0.128, beyond_traded_strikes: false, missing: {} },
    },
    {
      strike_paise: 2_000_000,
      ce: { price_paise: 7100, spread_paise: 10, spread_days: 14, at_the_start_paise: 6915, iv: 0.128, beyond_traded_strikes: false, missing: {} },
      pe: { price_paise: 5975, spread_paise: 10, spread_days: 14, at_the_start_paise: 6460, iv: 0.128, beyond_traded_strikes: false, missing: {} },
    },
    {
      strike_paise: 2_005_000,
      ce: { price_paise: 4775, spread_paise: 10, spread_days: 9, at_the_start_paise: 4665, iv: 0.128, beyond_traded_strikes: false, missing: {} },
      pe: { price_paise: 8650, spread_paise: 15, spread_days: 12, at_the_start_paise: 9210, iv: 0.128, beyond_traded_strikes: false, missing: {} },
    },
  ],
}

export const PEAK: PeakSince = {
  since_ts: 1678868940000,
  way: 'fall',
  highest: { paise: 9320, ts: 1678871160000, spot_paise: 1_995_830 },
  days_highest: { paise: 9320, ts: 1678871160000 },
  level_to_see_it_again_paise: 1_995_340,
  moves_still_paise: -5115,
  measured_as_far_percent: 3.0,
  went: { index_paise: -2505, time_paise: -200, cooled_paise: -155 },
  worth_at_the_peak_s_level: [
    { by_ts: 1678873500000, paise: 8840, taken_paise: 480, by_time_paise: 330, by_calmer_prices_paise: 150 },
    { by_ts: 1678874400000, paise: 8655, taken_paise: 665, by_time_paise: 510, by_calmer_prices_paise: 155 },
  ],
  missing: {},
}
