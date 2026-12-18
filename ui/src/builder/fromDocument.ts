import {
  type BreakoutDraft,
  DTES,
  type Draft,
  type ParameterDraft,
  type SideDraft,
  WEEKDAYS,
  type Weekday,
  straddle,
  toDocument,
} from './draft'
import { DECISION_BAR_CHOICES } from './decisionBars'
import { REENTRY_ON, checkFrom, legsFrom, lockFrom, reentryKind } from './fromLeg'
import { type Json, choice, list, record, rupees, rupeesText, strings, text } from './reading'
import { percentOfFraction } from './values'

const NO_OVERALL_RISK = {
  stop_loss: null,
  target: null,
  trailing: null,
  lock_and_trail: null,
  daily_limits: null,
  hybrid_stop_loss: null,
  check_on: { type: 'ltp' },
}

function underlyingFrom(value: unknown): Partial<Draft> {
  const underlying = record(value)
  return underlying.type === 'stock'
    ? { underlying: text(underlying.symbol), underlyingKind: 'stock' }
    : { underlying: text(underlying.name), underlyingKind: 'index' }
}

function holdingFrom(value: unknown): Partial<Draft> {
  const type = record(value)
  if (type.type === 'btst') {
    return { holding: 'btst', exitNextDayAt: text(type.exit_next_day_at) }
  }
  if (type.type === 'positional') {
    return { holding: 'positional', entryDte: text(type.entry_dte), exitDte: text(type.exit_dte), exitAt: text(type.exit_at) }
  }
  return { holding: 'intraday' }
}

function timingFrom(value: unknown): Partial<Draft> {
  const timing = record(value)
  const entry = record(timing.entry)
  const window = list(entry.between)
  const times = window.length > 0 ? { entry: 'between' as const, from: text(window[0]), to: text(window[1]) } : { entry: 'at' as const, at: text(entry.at) }
  const decideOnBars = choice(timing.decide_on_bars, DECISION_BAR_CHOICES, 'none')
  return { ...times, exitTime: text(timing.exit_time), noReentryAfter: text(timing.no_reentry_after), decideOnBars }
}

function dteFrom(value: unknown): Partial<Draft> {
  if (!Array.isArray(value)) {
    return { dteEvery: true, dte: [...DTES], dteMore: '' }
  }
  const chips = value.filter((each): each is number => DTES.includes(each as number))
  const more = value.filter((each) => !DTES.includes(each as number))
  return { dteEvery: false, dte: chips, dteMore: more.map(text).join(', ') }
}

function vixFrom(value: unknown): Partial<Draft> {
  const vix = record(value)
  if (vix.op === undefined) {
    return { vixOp: 'off', vixValue: '', vixAt: 'entry' }
  }
  return {
    vixOp: choice(vix.op, ['above', 'below'], 'above'),
    vixValue: rupees(vix.value_x100),
    vixAt: choice(vix.at, ['entry', 'day_open'], 'entry'),
  }
}

function regimesFrom(value: unknown) {
  return Object.fromEntries(Object.entries(record(value)).map(([regime, labels]) => [regime, strings(labels)]))
}

function filtersFrom(value: unknown): Partial<Draft> {
  const filters = record(value)
  const weekdays = filters.weekdays === null || filters.weekdays === undefined ? WEEKDAYS : strings(filters.weekdays)
  return {
    ...dteFrom(filters.dte),
    weekdays: WEEKDAYS.filter((day: Weekday) => weekdays.includes(day)),
    ...vixFrom(filters.vix),
    regimes: regimesFrom(filters.regimes),
    excludedDates: strings(filters.excluded_dates).join(', '),
  }
}

function sourceFrom(value: unknown): Partial<BreakoutDraft> {
  const source = record(value)
  if (source.future !== undefined) {
    return { source: 'future', sourceSlot: choice(source.future, ['current', 'mid', 'far'], 'current') }
  }
  return source.leg === undefined ? { source: 'spot' } : { source: 'leg', sourceLeg: text(source.leg) }
}

function bufferFrom(value: unknown): Partial<BreakoutDraft> {
  const buffer = record(value)
  if (buffer.type === 'pct') {
    return { bufferKind: 'pct', buffer: text(buffer.value) }
  }
  return buffer.type === 'points' ? { bufferKind: 'points', buffer: rupees(buffer.value_paise) } : { bufferKind: 'none', buffer: '' }
}

function breakoutFrom(entry: Json, base: BreakoutDraft): BreakoutDraft {
  const check = checkFrom(entry.check_on)
  return {
    ...base,
    kind: choice(entry.kind, ['intraday', 'btst', 'positional'], 'intraday'),
    rangeDays: text(entry.range_days),
    ...sourceFrom(entry.source),
    start: text(entry.range_start),
    end: text(entry.range_end),
    side: choice(entry.breakout, ['high', 'low', 'either'], 'either'),
    ...bufferFrom(entry.buffer),
    onHigh: strings(record(entry.on_high).open),
    onLow: strings(record(entry.on_low).open),
    stopAtRange: entry.stop_loss_at_range === 'opposite_end',
    checkOn: check.kind,
    checkTimeframe: check.timeframe,
  }
}

function sideFrom(value: unknown, index: number): SideDraft {
  const side = record(value)
  const { kind, text: stop } = stopFrom(side.stop_loss)
  return {
    id: `side-${index + 1}`,
    expr: text(side.expr),
    open: strings(side.open),
    maxEntries: text(side.max_entries),
    exits: exitsFrom(side.exit_conditions),
    stopKind: kind,
    stop,
  }
}

function entryFrom(value: unknown, base: Draft, legs: Draft['legs']): Partial<Draft> {
  const entry = record(value)
  switch (entry.type) {
    case 'overall_momentum':
      return {
        entryKind: 'overall_momentum',
        overallMove: choice(entry.move, ['points_up', 'points_down'], 'points_down'),
        overallMoveRupees: rupees(entry.value_paise),
      }
    case 'range_breakout':
      return { entryKind: 'range_breakout', breakout: breakoutFrom(entry, base.breakout) }
    case 'condition':
      return { entryKind: 'condition', expr: text(entry.expr), maxEntries: text(entry.max_entries) }
    case 'condition_sides':
      return {
        entryKind: 'condition_sides',
        maxEntries: text(entry.max_entries),
        books: choice(entry.books, ['shared', 'per_side'], 'shared'),
        sides: list(entry.sides).map(sideFrom),
      }
    default:
      return { entryKind: legs.some((each) => each.momentum !== 'none') ? 'momentum' : 'at_time' }
  }
}

function stopFrom(value: unknown): { kind: Draft['overallStopKind']; text: string } {
  const stop = record(value)
  if (stop.type === 'premium_pct') {
    return { kind: 'premium_pct', text: text(stop.value) }
  }
  if (stop.type === undefined) {
    return { kind: 'none', text: '' }
  }
  const amount = stop.value_paise
  return { kind: 'mtm', text: typeof amount === 'number' ? rupeesText(-amount) : text(amount) }
}

function overallStopFrom(value: unknown): Partial<Draft> {
  const { kind, text: stop } = stopFrom(value)
  return { overallStopKind: kind, overallStop: stop }
}

function overallTargetFrom(value: unknown): Partial<Draft> {
  const target = record(value)
  if (target.type === 'premium_pct') {
    return { overallTargetKind: 'premium_pct', overallTarget: text(target.value) }
  }
  return target.type === 'mtm'
    ? { overallTargetKind: 'mtm', overallTarget: rupees(target.value_paise) }
    : { overallTargetKind: 'none', overallTarget: '' }
}

function hybridFrom(value: unknown): Partial<Draft> {
  const hybrid = record(value)
  return {
    hybridMode: choice(hybrid.mode, ['protect_profit', 'cut_loss'], 'none'),
    hybridActivation: text(hybrid.activation_decay_percent),
    hybridBase: rupees(hybrid.base_sl),
    hybridHard: rupees(hybrid.hard_sl),
    hybridScaling: rupees(hybrid.scaling_factor),
    hybridTrail: hybrid.trail_down_with_profit === true,
    hybridTrailDistance: rupees(hybrid.trail_distance_paise),
  }
}

function overallFrom(value: unknown): Partial<Draft> {
  const risk = record(value)
  const trailing = record(risk.trailing)
  const lock = lockFrom(risk.lock_and_trail)
  const limits = record(risk.daily_limits)
  const check = checkFrom(risk.check_on)
  return {
    ...overallStopFrom(risk.stop_loss),
    ...overallTargetFrom(risk.target),
    overallTrailX: rupees(trailing.x_paise),
    overallTrailY: rupees(trailing.y_paise),
    overallLockAt: lock.at,
    overallLockProfit: lock.profit,
    overallTrailEvery: lock.every,
    overallTrailBy: lock.by,
    dailyMaxLoss: rupees(limits.max_loss_paise),
    dailyMaxProfit: rupees(limits.max_profit_paise),
    overallCheckOn: check.kind,
    overallCheckTimeframe: check.timeframe,
    ...hybridFrom(risk.hybrid_stop_loss),
  }
}

function overallReentryFrom(value: unknown): Partial<Draft> {
  const reentry = record(value)
  if (reentry.type === undefined) {
    return { overallReentryKind: 'none', overallReentries: '' }
  }
  return {
    overallReentryKind: reentryKind(reentry.type),
    overallReentryOn: choice(reentry.on, REENTRY_ON, 'stop_loss'),
    overallReentries: text(reentry.max_count),
  }
}

function parameterFrom([name, value]: [string, unknown]): ParameterDraft {
  const stored = record(value)
  const sweep = record(stored.sweep)
  const base = { name, value: text(stored.value), values: '', from: '', to: '', step: '' }
  if (sweep.values !== undefined) {
    return { ...base, sweep: 'values', values: list(sweep.values).map(text).join(', ') }
  }
  if (sweep.from !== undefined) {
    return { ...base, sweep: 'range', from: text(sweep.from), to: text(sweep.to), step: text(sweep.step) }
  }
  return { ...base, sweep: 'none' }
}

function oneAtATimeFrom(value: unknown): Partial<Draft> {
  if (value === null || value === undefined) {
    return { oneAtATime: false, onePick: 'highest_premium', oneMaxEntries: '' }
  }
  const rule = record(value)
  return { oneAtATime: true, onePick: choice(rule.pick, ['highest_premium'], 'highest_premium'), oneMaxEntries: text(rule.max_entries) }
}

function exitsFrom(value: unknown) {
  return list(value).map((each) => {
    const exit = record(each)
    return { expr: text(exit.expr), exit: text(exit.exit) }
  })
}

export function fromDocument(document: unknown): Draft {
  const stored = record(document)
  const base = straddle()
  const session = record(stored.session)
  const settings = record(stored.leg_settings)
  const legs = legsFrom(stored.legs)
  const lazyLegs = legsFrom(stored.lazy_legs)
  return {
    ...base,
    name: text(stored.name),
    description: text(stored.description),
    ...underlyingFrom(stored.underlying),
    sessionStart: text(session.start),
    sessionEnd: text(session.end),
    ...holdingFrom(stored.strategy_type),
    ...timingFrom(stored.timing),
    ...filtersFrom(stored.filters),
    ...entryFrom(stored.entry, base, [...legs, ...lazyLegs]),
    exits: exitsFrom(stored.exit_conditions),
    legs,
    lazyLegs,
    ...overallFrom(stored.overall_risk),
    ...overallReentryFrom(stored.overall_reentry),
    trailToBreakeven: choice(record(settings.trail_to_breakeven).mode, ['all_legs', 'sl_legs_only'], 'none'),
    squareOff: choice(settings.square_off, ['partial', 'complete'], 'partial'),
    parameters: Object.entries(record(stored.parameters)).map(parameterFrom),
    slippage: text(record(stored.slippage).pct_of_premium),
    ruinLevel: percentOfFraction(stored.ruin_level),
    dteBasis: choice(stored.dte_basis, ['calendar', 'session'], 'calendar'),
    selectionPrice: choice(stored.selection_price, ['ltp', 'mid'], 'ltp'),
    onUnresolved: choice(stored.on_unresolved_leg, ['skip_day', 'skip_leg'], 'skip_day'),
    unfilledCancel: text(stored.unfilled_entry_cancel_seconds),
    ...oneAtATimeFrom(stored.one_at_a_time),
  }
}

function absent(value: unknown) {
  return value === null || value === undefined
}

function isRecord(value: unknown): value is Json {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function arrayDifferences(stored: unknown[], written: unknown[], path: string) {
  const longest = Math.max(stored.length, written.length)
  return Array.from({ length: longest }, (_, index) => differences(stored[index], written[index], `${path}/${index}`)).flat()
}

export function differences(stored: unknown, written: unknown, path = ''): string[] {
  if (absent(stored) && absent(written)) {
    return []
  }
  if (Array.isArray(stored) && Array.isArray(written)) {
    return arrayDifferences(stored, written, path)
  }
  if (isRecord(stored) && isRecord(written)) {
    const keys = [...new Set([...Object.keys(stored), ...Object.keys(written)])]
    return keys.flatMap((key) => differences(stored[key], written[key], `${path}/${key}`))
  }
  return stored === written ? [] : [path]
}

function normal(document: unknown) {
  if (!isRecord(document)) {
    return document
  }
  const { entry, overall_risk: risk, dte_basis: basis } = document
  return {
    ...document,
    dte_basis: basis === 'calendar' ? undefined : basis,
    entry: isRecord(entry) && entry.books === 'shared' ? { ...entry, books: null } : entry,
    overall_risk: risk === null ? NO_OVERALL_RISK : risk,
  }
}

export function readDocument(document: unknown) {
  const draft = fromDocument(document)
  return { draft, unread: differences(normal(document), toDocument(draft)) }
}
