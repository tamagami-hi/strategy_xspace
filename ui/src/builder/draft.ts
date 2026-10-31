export type Weekday = 'mon' | 'tue' | 'wed' | 'thu' | 'fri'
export const WEEKDAYS: Weekday[] = ['mon', 'tue', 'wed', 'thu', 'fri']
export const DTES = [0, 1, 2, 3, 4, 5, 6]

export type LevelKind = 'none' | 'pct' | 'points'
export type StrikeKind = 'ATM' | 'ITM' | 'OTM' | 'exact'
export type MomentumKind = 'none' | 'pct_up' | 'pct_down' | 'points_up' | 'points_down'

export interface LegDraft {
  id: string
  action: 'sell' | 'buy'
  side: 'CE' | 'PE'
  lots: string
  strike: StrikeKind
  steps: string
  strikeRupees: string
  stopKind: LevelKind
  stopValue: string
  targetKind: LevelKind
  targetValue: string
  checkOn: 'ltp' | 'touch'
  reentries: string
  momentum: MomentumKind
  momentumValue: string
}

export interface Draft {
  name: string
  description: string
  underlying: string
  entry: 'at' | 'between'
  at: string
  from: string
  to: string
  exitTime: string
  noReentryAfter: string
  dte: number[]
  dteEvery: boolean
  dteMore: string
  weekdays: Weekday[]
  vixOp: 'off' | 'above' | 'below'
  vixValue: string
  vixAt: 'entry' | 'day_open'
  excludedDates: string
  legs: LegDraft[]
  overallStop: string
  slippage: string
  selectionPrice: 'ltp' | 'mid'
  onUnresolved: 'skip_day' | 'skip_leg'
  squareOff: 'partial' | 'complete'
}

export function leg(id: string, side: 'CE' | 'PE'): LegDraft {
  return {
    id,
    action: 'sell',
    side,
    lots: '1',
    strike: 'ATM',
    steps: '1',
    strikeRupees: '',
    stopKind: 'pct',
    stopValue: '25',
    targetKind: 'none',
    targetValue: '',
    checkOn: 'ltp',
    reentries: '1',
    momentum: 'none',
    momentumValue: '',
  }
}

export function straddle(): Draft {
  return {
    name: 'NIFTY 09:20 short straddle',
    description: '',
    underlying: 'NIFTY',
    entry: 'at',
    at: '09:20:00',
    from: '09:20:00',
    to: '09:30:00',
    exitTime: '15:15:00',
    noReentryAfter: '14:30:00',
    dte: [...DTES],
    dteEvery: false,
    dteMore: '',
    weekdays: [...WEEKDAYS],
    vixOp: 'off',
    vixValue: '',
    vixAt: 'entry',
    excludedDates: '',
    legs: [leg('ce_short', 'CE'), leg('pe_short', 'PE')],
    overallStop: '6000',
    slippage: '',
    selectionPrice: 'ltp',
    onUnresolved: 'skip_day',
    squareOff: 'partial',
  }
}

export function seconds(time: string) {
  return /^\d\d:\d\d$/.test(time) ? `${time}:00` : time
}

export function number(text: string): number | string | null {
  const trimmed = text.trim()
  if (trimmed === '') {
    return null
  }
  const value = Number(trimmed)
  return Number.isFinite(value) ? value : trimmed
}

function words(text: string) {
  return text.split(/[\s,]+/).filter((word) => word !== '')
}

const DATE = /^(\d{4})-(\d{2})-(\d{2})$/

function isDate(text: string) {
  const found = DATE.exec(text)
  if (!found) {
    return false
  }
  const [year, month, day] = found.slice(1).map(Number)
  const date = new Date(Date.UTC(year, month - 1, day))
  return date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day
}

export function notDates(text: string) {
  return words(text).filter((word) => !isDate(word))
}

function datesOf(text: string) {
  const dates = [...new Set(words(text))].sort()
  return dates.length === 0 ? null : dates
}

const RUPEES = /^(-?)(\d+)(?:\.(\d{1,2}))?$/

export function paise(rupees: string): number | string | null {
  const trimmed = rupees.trim()
  if (trimmed === '') {
    return null
  }
  const found = RUPEES.exec(trimmed)
  if (!found) {
    return trimmed
  }
  const [, sign, whole, fraction = ''] = found
  const value = Number(whole) * 100 + Number(fraction.padEnd(2, '0'))
  return sign === '-' ? -value : value
}

function level(kind: LevelKind, value: string) {
  if (kind === 'pct') {
    return { type: 'pct', value: number(value) }
  }
  if (kind === 'points') {
    return { type: 'points', value_paise: paise(value) }
  }
  return null
}

function strikeOf(draft: LegDraft) {
  if (draft.strike === 'exact') {
    return { type: 'exact_strike', strike_paise: paise(draft.strikeRupees) }
  }
  const selection = draft.strike === 'ATM' ? 'ATM' : `${draft.strike}${draft.steps.trim()}`
  return { type: 'strike_type', selection }
}

function momentumOf(draft: LegDraft) {
  if (draft.momentum === 'none') {
    return null
  }
  const points = draft.momentum.startsWith('points')
  return { type: draft.momentum, value: points ? paise(draft.momentumValue) : number(draft.momentumValue) }
}

function legOf(draft: LegDraft) {
  const reentries = number(draft.reentries)
  return {
    id: draft.id,
    instrument: { type: 'option', side: draft.side },
    action: draft.action,
    lots: number(draft.lots),
    strike: strikeOf(draft),
    risk: {
      stop_loss: level(draft.stopKind, draft.stopValue),
      target: level(draft.targetKind, draft.targetValue),
      trailing: null,
      timed_trailing: null,
      lock_and_trail: null,
      check_on: { type: draft.checkOn },
    },
    reentry: reentries === null || reentries === 0 ? null : { on: 'stop_loss', type: 're_cost', max_count: reentries },
    momentum: momentumOf(draft),
    on_stop_loss: { open_lazy: [] },
    on_target: { open_lazy: [] },
  }
}

function dteOf(draft: Draft) {
  if (draft.dteEvery) {
    return null
  }
  const typed = words(draft.dteMore).map(number)
  const chosen = new Set([...draft.dte, ...typed.filter((each) => typeof each === 'number')])
  const others = new Set(typed.filter((each) => typeof each === 'string'))
  return [...[...chosen].sort((left, right) => left - right), ...others]
}

function vixOf(draft: Draft) {
  if (draft.vixOp === 'off') {
    return null
  }
  return { op: draft.vixOp, value_x100: paise(draft.vixValue), at: draft.vixAt }
}

export function toDocument(draft: Draft) {
  const entry = draft.entry === 'at' ? { at: seconds(draft.at) } : { between: [seconds(draft.from), seconds(draft.to)] }
  const stop = paise(draft.overallStop)
  return {
    schema_version: 1,
    name: draft.name,
    description: draft.description,
    kind: 'builder',
    underlying: { type: 'index', name: draft.underlying },
    session: { start: '09:15:00', end: '15:30:00' },
    strategy_type: { type: 'intraday' },
    capital: { source: 'run' },
    selection_price: draft.selectionPrice,
    on_unresolved_leg: draft.onUnresolved,
    parameters: {},
    timing: {
      entry,
      exit_time: seconds(draft.exitTime),
      no_reentry_after: draft.noReentryAfter.trim() === '' ? null : seconds(draft.noReentryAfter),
    },
    filters: {
      dte: dteOf(draft),
      weekdays: draft.weekdays.length === WEEKDAYS.length ? null : WEEKDAYS.filter((day) => draft.weekdays.includes(day)),
      vix: vixOf(draft),
      regimes: null,
      excluded_dates: datesOf(draft.excludedDates),
    },
    legs: draft.legs.map(legOf),
    lazy_legs: [],
    leg_settings: { square_off: draft.squareOff, trail_to_breakeven: null },
    overall_risk: {
      stop_loss: stop === null ? null : { type: 'mtm', value_paise: typeof stop === 'number' ? -stop : stop },
      target: null,
      trailing: null,
      lock_and_trail: null,
      daily_limits: null,
      hybrid_stop_loss: null,
      check_on: { type: 'ltp' },
    },
    overall_reentry: null,
    entry: { type: 'at_time' },
    exit_conditions: [],
    slippage: { pct_of_premium: number(draft.slippage) },
  }
}
