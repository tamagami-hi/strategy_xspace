import type { ErrorEnvelope } from '../../src/api/types'
import type {
  ChainAnswer,
  PeakSince,
  ReadingAnswer,
  WhatIfAsked,
  WhatIfOffer,
  WhatIfSetting,
  WhatIfState,
} from '../../src/api/types/whatif'

export { PICTURE } from './answeredPicture'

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
  past_days: { alike: 151, by_run: [{ from_ts: 1678872600000, to_ts: 1678874400000, days: 149 }], few: false },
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
  spread_added: true,
  strikes: [
    {
      strike_paise: 1_995_000,
      ce: { price_paise: 10_030, at_the_start_paise: 9755, iv: 0.128, beyond_traded_strikes: false, missing: {} },
      pe: { price_paise: 3905, at_the_start_paise: 4300, iv: 0.128, beyond_traded_strikes: false, missing: {} },
    },
    {
      strike_paise: 2_000_000,
      ce: { price_paise: 7100, at_the_start_paise: 6915, iv: 0.128, beyond_traded_strikes: false, missing: {} },
      pe: { price_paise: 5975, at_the_start_paise: 6460, iv: 0.128, beyond_traded_strikes: false, missing: {} },
    },
    {
      strike_paise: 2_005_000,
      ce: { price_paise: 4775, at_the_start_paise: 4665, iv: 0.128, beyond_traded_strikes: false, missing: {} },
      pe: { price_paise: 8650, at_the_start_paise: 9210, iv: 0.128, beyond_traded_strikes: false, missing: {} },
    },
  ],
}

export const READING: ReadingAnswer = {
  version: 1,
  line: 'normal',
  ts: 1678873800000,
  contract: 'pe:2000000',
  lot_units: 50,
  why: {
    from_paise: 6460,
    to_paise: 5975,
    index_paise: -320,
    time_paise: -165,
    volatility_paise: 0,
    smile_paise: 0,
    futures_gap_paise: 0,
    left_over_paise: 0,
    by_the_minute: {
      index_paise: [0, -125, -210, -265, -305, -330, -335, -325, -310, -285, -255, -235, -210, -195, -195, -200, -210, -235, -260, -290, -320],
      time_paise: [0, -10, -15, -25, -35, -40, -50, -60, -65, -75, -85, -90, -100, -110, -115, -125, -135, -140, -150, -160, -165],
      volatility_paise: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
      smile_paise: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
      futures_gap_paise: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    },
  },
  time: {
    ts: 1678872600000,
    price_paise: 6460,
    worth_now_paise: 0,
    time_value_paise: 6460,
    takes: [
      { by: 'minutes', by_ts: 1678873500000, paise: 125 },
      { by: 'close', by_ts: 1678874400000, paise: 250 },
      { by: 'next_morning', by_ts: 1678938600000, paise: 2390 },
    ],
    makes_good: [{ by: 'minutes', by_ts: 1678873500000, up_paise: null, down_paise: -255 }],
    if_nothing_moves: [6460, 6455, 6445, 6435, 6430, 6420, 6410, 6405, 6395, 6385, 6380, 6370, 6360, 6355, 6345, 6335, 6330, 6320, 6310, 6305, 6295, 6285, 6280, 6270, 6260, 6250, 6245, 6235, 6225, 6220, 6210],
    part_so_far: { lower: null, normal: 165, upper: null, added: null, real: null },
    trusted: null,
    missing: { trusted: 'not_judged_yet', 'makes_good.up': 'no_such_move' },
  },
  greeks: {
    picture: {
      spot_paise: 2_000_455,
      price_paise: 6460,
      iv: 0.128,
      delta: -0.4875,
      gamma: 0.002379,
      theta_next_hour_paise: -125,
      vega_a_point_paise: 520,
      one_strike_up_paise: -2145,
      one_strike_down_paise: 2735,
      one_strike_up_with_the_smile_paise: null,
      one_strike_down_with_the_smile_paise: null,
      missing: { with_the_smile: 'prices_not_passed' },
    },
    lines: {
      lower: null,
      normal: {
        spot_paise: 2_001_125,
        price_paise: 5975,
        iv: 0.128,
        delta: -0.4709,
        gamma: 0.002434,
        theta_next_hour_paise: -85,
        vega_a_point_paise: 510,
        one_strike_up_paise: -2055,
        one_strike_down_paise: 2660,
        one_strike_up_with_the_smile_paise: null,
        one_strike_down_with_the_smile_paise: null,
        missing: { with_the_smile: 'prices_not_passed' },
      },
      upper: null,
      added: null,
      real: null,
    },
    missing: { lower: 'prices_not_passed', upper: 'prices_not_passed', added: 'no_added_line', real: 'not_reached_yet' },
  },
  peak: null,
  smile: {
    start: [
      { strike_paise: 1_980_000, iv: 0.141 },
      { strike_paise: 1_990_000, iv: 0.133 },
      { strike_paise: 2_000_000, iv: 0.128 },
      { strike_paise: 2_010_000, iv: 0.126 },
      { strike_paise: 2_020_000, iv: 0.127 },
    ],
    there: [
      { strike_paise: 1_980_000, iv: 0.143 },
      { strike_paise: 1_990_000, iv: 0.134 },
      { strike_paise: 2_000_000, iv: 0.128 },
      { strike_paise: 2_010_000, iv: 0.126 },
      { strike_paise: 2_020_000, iv: 0.128 },
    ],
  },
  priced_in: { priced_percent: 0.52, moved_percent: 0.61, times: 1.17 },
  table: {
    index_percent: [-8, -5, -3, -2, -1, 0, 1, 2, 3, 5, 8],
    volatility_times: [0.8, 1, 1.25, 1.5, 2],
    paise: [
      [158_965, 98_930, 58_910, 38_900, 19_310, 4675, 300, 5, 0, 0, 0],
      [158_965, 98_930, 58_910, 38_940, 19_875, 5975, 770, 35, 0, 0, 0],
      [158_965, 98_930, 58_920, 39_110, 20_820, 7600, 1615, 180, 10, 0, 0],
      [158_965, 98_930, 58_965, 39_460, 21_955, 9230, 2670, 495, 55, 0, 0],
      [158_965, 98_940, 59_335, 40_705, 24_545, 12_485, 5160, 1685, 425, 10, 0],
    ],
  },
  range: { by_the_rule_s_range_paise: [5795, 6155] },
  missing: { peak: 'no_fast_move' },
}

export const PEAK: PeakSince = {
  since_ts: 1678868940000,
  way: 'fall',
  highest: { paise: 9320, ts: 1678871160000, spot_paise: 1_991_040 },
  days_highest: { paise: 9320, ts: 1678871160000 },
  level_to_see_it_again_paise: 1_989_465,
  moves_still_paise: -13_590,
  measured_as_far_percent: 3.0,
  went: { index_paise: -2640, time_paise: -610, cooled_paise: -420 },
  missing: {},
}
