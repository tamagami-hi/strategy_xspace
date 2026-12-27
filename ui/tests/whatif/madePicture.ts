import type { CountGrid, PathLineName, PictureAnswer, PictureChart, RankedPaths, WhatIfPaise } from '../../src/api/types/whatif'

export const MINUTE = 60_000
export const OPEN = Date.UTC(2026, 7, 12, 3, 45)
const PATHS = 8
const NO_BEYOND = [0, 0] as const

export function closeOf(minute: number) {
  return OPEN + minute * MINUTE
}

export function lineOf(line: PathLineName, ...values: WhatIfPaise[]) {
  return { line, values }
}

export const SPOT_ANSWER: PictureChart & { grid: CountGrid } = {
  of: 'spot',
  edges: { lower: [10_000, 9_800, 9_700], upper: [10_000, 10_200, 10_300] },
  middle: [10_000, 10_010, 10_020],
  lines: [lineOf('lower', 10_000, 9_810, 9_720), lineOf('normal', 10_000, 10_000, 10_030), lineOf('upper', 10_000, 10_190, 10_310), null],
  grid: { from: 9_600, step: 200, counts: [[0, 0, 8, 0], [0, 2, 5, 1], [1, 3, 3, 1]], beyond: [NO_BEYOND, NO_BEYOND, NO_BEYOND] },
  beyond_traded_strikes: false,
  without_a_price: 0,
  pivots: null,
  missing: {},
}

export const PUT_ANSWER: PictureChart = {
  ...SPOT_ANSWER,
  of: 'pe:2500000',
  edges: { lower: [5_000, 4_900, 4_800], upper: [5_000, 5_300, 5_500] },
  middle: [5_000, 5_050, 5_060],
  lines: [
    lineOf('lower', 5_000, 5_280, 5_450),
    lineOf('normal', 5_000, 5_040, 5_050),
    lineOf('upper', 5_000, 4_910, 4_790),
    lineOf('added', 5_000, 5_100, 5_200),
  ],
}

export const IV_ANSWER: PictureChart = {
  ...SPOT_ANSWER,
  of: 'atm_iv',
  edges: { lower: [128_000, 125_000, 124_000], upper: [128_000, 133_000, 136_500] },
  middle: [128_000, 128_100, 128_200],
  grid: { ...SPOT_ANSWER.grid, from: 120_000, step: 5_000, beyond: [NO_BEYOND, NO_BEYOND, NO_BEYOND], counts: [[0, 8, 0, 0], [0, 6, 2, 0], [1, 5, 1, 1]] },
}

export function answer(overrides: Partial<PictureAnswer> = {}): PictureAnswer {
  return {
    version: 7,
    minute_ts: closeOf(3),
    closes_ts: closeOf(5),
    step_ms: MINUTE,
    minutes: 3,
    paths: PATHS,
    charts: [SPOT_ANSWER, PUT_ANSWER, IV_ANSWER],
    first: { minute_ts: closeOf(1), lower: [9_900, 9_800, 9_750, 9_700, 9_650], upper: [10_100, 10_200, 10_250, 10_300, 10_350] },
    ago: { after_ms: 60 * MINUTE, from_ts: closeOf(2), lower: [9_850, 9_820], upper: [10_150, 10_180] },
    expected: { options_percent: null, half_of_the_paths_percent: null, further_apart_than_95_of_100_days: null },
    halted: { paths: 0, from_ts: null },
    turns: null,
    ...overrides,
  }
}

export function spotWith(part: Partial<PictureChart>, overrides: Partial<PictureAnswer> = {}): PictureAnswer {
  return answer({ charts: [{ ...SPOT_ANSWER, ...part }], ...overrides })
}

export const RANKED: RankedPaths = {
  form: 'average_gap',
  since_ts: closeOf(1),
  scored_ts: closeOf(3),
  passed: null,
  within_paise: 1420,
  close_paths: 37,
  missing: {},
  closest: Array.from({ length: 10 }, (_, at) => ({ rank: at + 1, path: 1204 - 7 * at, average_gap_paise: 300 + 10 * at, largest_gap_paise: 900 + 10 * at, now_paise: 50 - 10 * at })),
}

export function rankedAnswer(change: Partial<RankedPaths> = {}): PictureAnswer {
  const lists = RANKED.closest.map((_, at) => [10_000, 10_000 + 10 * at, 10_010, 10_020, 10_300 - 80 * at])
  return answer({
    ranked: { ...RANKED, ...change },
    charts: [
      { ...SPOT_ANSWER, ranked: lists },
      { ...PUT_ANSWER, ranked: lists.map((list) => list.map((paise) => paise / 2)) },
      IV_ANSWER,
    ],
  })
}
