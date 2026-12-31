import type { LiveChain, LiveQuote } from '../../src/api/types/live'
import type { NewReplay, ReplayState } from '../../src/api/types/replay'
import type { TableAnswer } from '../../src/api/types/whatifTable'
import type { ChainAnswer, PictureAnswer, PictureChart, RankedPaths, ReadingAnswer, WhatIfOffer, WhatIfSetting } from '../../src/api/types/whatif'
import { CHAIN, OFFER, PICTURE, READING, SETTING } from '../whatif/answers'
import { TABLE } from '../whatif/table/answeredTable'

const MINUTE = 60_000
const SECOND = 1_000
const DAY_MINUTES = 375
const FIRST_DRAWN = 30
const ATM = 2_000_000
const STEP = 5_000
const GRID_STEPS = 48
const PATHS = 2_000
const FEWEST_TRIED = 15
const IV_SERIES = 100
const EVERY_LINE = [
  ['lower', -2.1],
  ['normal', 0.2],
  ['upper', 2.1],
] as const

export const PAST_DAY = '2023-03-15'
export const EXPIRY_DAY = '2023-03-16'
export const SECONDS_DAY = '2026-08-31'
export const THE_OFFER: WhatIfOffer = { ...OFFER, spreads: null, missing: { spreads: 'not_built_yet' } }

function opensAt(date: string) {
  return Date.parse(`${date}T09:15:00+05:30`)
}

function round(value: number) {
  return Math.round(value / 5) * 5
}

function spotAt(minute: number) {
  return round(ATM + 455 + 2_400 * Math.sin(minute / 23) + 900 * Math.sin(minute / 5) - 3 * minute)
}

function levelAt(of: string, minute: number) {
  if (of === 'spot') {
    return spotAt(minute)
  }
  if (of.includes('iv')) {
    return Math.round(128_000 + 3_000 * Math.sin(minute / 31))
  }
  const away = Math.abs(spotAt(minute) - ATM) / 40
  return round((of.includes('straddle') ? 13_400 : 6_700) + away - 8 * minute)
}

function spreadOf(of: string) {
  return of === 'spot' ? 520 : of.includes('iv') ? 900 : 190
}

function bell(place: number) {
  return Math.exp((-place * place) / 2)
}

function countsAt(ahead: number) {
  if (ahead === 0) {
    return Array.from({ length: GRID_STEPS }, (_, at) => (at === GRID_STEPS / 2 ? PATHS : 0))
  }
  const width = (GRID_STEPS / 7) * Math.sqrt(ahead / DAY_MINUTES)
  const weights = Array.from({ length: GRID_STEPS }, (_, at) => bell((at + 0.5 - GRID_STEPS / 2) / width))
  const whole = weights.reduce((sum, each) => sum + each, 0)
  return weights.map((each) => Math.round((each / whole) * PATHS))
}

function chartOf(of: string, minute: number, ranked: RankedPaths): PictureChart {
  const from = levelAt(of, minute)
  const size = spreadOf(of)
  const ahead = Array.from({ length: DAY_MINUTES - minute + 1 }, (_, at) => at)
  const along = (times: number, wave = 0) => ahead.map((at) => round(from + times * size * Math.sqrt(at) + wave * size * Math.sin(at / 11)))
  const step = (size * Math.sqrt(DAY_MINUTES) * 7) / GRID_STEPS
  const pathOf = (path: number) => ahead.map((at) => round(from + ((path % 7) - 3) * 0.3 * size * Math.sqrt(at) + size * (Math.sin((at + path) / 9) - Math.sin(path / 9))))
  const spot = PICTURE.charts[0]
  return {
    ...spot,
    of,
    edges: { lower: along(-2.3), upper: along(2.3) },
    middle: along(0),
    lines: [...EVERY_LINE.map(([line, times]) => ({ line, values: along(times, 0.8) })), null],
    grid: { from: Math.round(from - (GRID_STEPS / 2) * step), step: Math.round(step), counts: ahead.map(countsAt), beyond: ahead.map(() => [0, 0] as const) },
    tables: of === 'spot' ? spot.tables?.filter(({ line }) => line !== 'added') : undefined,
    pivots: of === 'spot' ? spot.pivots : null,
    ranked: ranked.closest.length === 0 ? null : ranked.closest.map(({ path }) => pathOf(path)),
  }
}

export class MadeDay {
  minute: number
  keptAt: number
  seed = SETTING.seed
  playing = false
  second = 0
  asks = 0
  missing: readonly number[] = []

  readonly date: string

  constructor(date: string = PAST_DAY, minute = FIRST_DRAWN) {
    this.date = date
    this.minute = minute
    this.keptAt = minute
  }

  at(minute: number) {
    return opensAt(this.date) + minute * MINUTE
  }

  goTo(ts: number) {
    this.minute = Math.min(DAY_MINUTES, Math.max(1, Math.floor((ts - opensAt(this.date)) / MINUTE)))
    this.second = 0
    this.keptAt = Math.min(this.keptAt, this.minute)
  }

  opened({ source }: NewReplay, live?: { snapshot: boolean; what_if: WhatIfSetting | null }) {
    const strikes = Array.from({ length: 21 }, (_, at) => ATM + (at - 10) * STEP)
    return {
      replay_id: 'made',
      grid: { first_ts: this.at(0), last_ts: this.at(DAY_MINUTES), seconds: DAY_MINUTES * 60, gaps: [], step_seconds: 60 },
      chain: { expiry: SETTING.expiry, strikes },
      ...(source === undefined ? {} : { source }),
      ...(source === 'candles' ? { candles: { files: [], refused_frames: {}, no_chain: null } } : {}),
      ...(live === undefined ? {} : { live }),
    }
  }

  setting(): WhatIfSetting {
    const start = this.at(this.keptAt)
    return { ...SETTING, seed: this.seed, line: null, line_reached_by_paths: null, day: this.date, start_ts: start, minute_ts: start, closes_ts: this.at(DAY_MINUTES) }
  }

  state(): ReplayState {
    const ts = this.at(this.minute)
    return {
      ts: ts + this.second * SECOND,
      speed: 1,
      playing: this.playing,
      spot_paise: spotAt(this.minute),
      vix_x100: 1372,
      positions: [],
      closed: [],
      pnl: null,
      chain_version: 1,
      what_if: { version: this.minute, minute_ts: ts, left_out: 0, waiting: false, refused: null, near: null },
    }
  }

  ranked(): RankedPaths {
    const isEarly = this.minute - this.keptAt < FEWEST_TRIED
    const closest = [1204, 77, 1650, 913, 402, 1881, 256, 1429, 68, 1117].map((path, at) => ({ rank: at + 1, path, average_gap_paise: 400 + 20 * at, largest_gap_paise: 1100 + 20 * at, now_paise: 120 - 30 * at }))
    return {
      form: 'average_gap',
      since_ts: this.at(this.keptAt),
      scored_ts: this.at(this.minute),
      passed: null,
      within_paise: isEarly ? null : 1420,
      close_paths: isEarly ? null : 37,
      closest: isEarly ? [] : closest,
      missing: isEarly ? { closest: 'too_early' } : {},
    }
  }

  picture(keys: readonly string[]): PictureAnswer {
    const ranked = this.ranked()
    const charts = keys.map((of) => chartOf(of, this.minute, ranked))
    const first = chartOf('spot', this.keptAt, { ...ranked, closest: [] }).edges
    return {
      ...PICTURE,
      version: this.minute,
      minute_ts: this.at(this.minute),
      closes_ts: this.at(DAY_MINUTES),
      minutes: DAY_MINUTES - this.minute + 1,
      charts,
      first: { minute_ts: this.at(this.keptAt), ...first },
      turns: PICTURE.turns && { ...PICTURE.turns, until_ts: this.at(DAY_MINUTES - 15) },
      ranked,
    }
  }

  chain(ts: number): ChainAnswer {
    return { ...CHAIN, version: this.minute, ts }
  }

  liveChain(underlying: string): LiveChain {
    this.asks += 1
    const ts = this.at(this.minute) + this.asks * SECOND
    const price = (paise: number): LiveQuote => ({ price_paise: paise, heard_ts: ts - SECOND, missing: null })
    const at = [-2, -1, 0, 1, 2]
    return {
      underlying,
      now_ts: ts,
      ts,
      from: 'line',
      expiry: SETTING.expiry,
      index_paise: spotAt(this.minute) + 5 * this.asks,
      vix_x100: 1_250,
      at_the_money_paise: ATM,
      strikes: at.map((away) => ({ strike_paise: ATM + away * STEP, ce: price(levelAt('ce', this.minute) - away * 500 + 5 * this.asks), pe: price(levelAt('pe', this.minute) + away * 500 - 5 * this.asks) })),
    }
  }

  reading(ts: number, contract: string): ReadingAnswer {
    return { ...READING, version: this.minute, ts, contract }
  }

  table(about: URLSearchParams): TableAnswer {
    const now = this.at(this.minute)
    const rows = TABLE.rows?.map((row) => (row.is_settlement ? row : { ...row, ts: now + (row.minutes ?? 0) * MINUTE }))
    return { ...TABLE, version: this.minute, minute_ts: now, contract: about.get('contract') ?? TABLE.contract, now: { ...TABLE.now, ts: now }, rows: rows ?? null }
  }

  series(of: string, isWhole: boolean) {
    const last = isWhole ? DAY_MINUTES : this.minute
    const held = Array.from({ length: last }, (_, at) => at).filter((minute) => !this.missing.includes(minute))
    const scale = of.includes('iv') ? IV_SERIES : 1
    const value = held.map((minute) => levelAt(of, minute + 1) / scale)
    const open = held.map((minute) => levelAt(of, minute) / scale)
    const room = of === 'spot' ? 150 : 25
    return {
      from_ts: this.at(0),
      after: held.map((minute) => minute * 60),
      value,
      open,
      high: value.map((each, at) => Math.max(each, open[at]) + room),
      low: value.map((each, at) => Math.min(each, open[at]) - room),
      source: 'candles',
      step_seconds: 60,
    }
  }
}
