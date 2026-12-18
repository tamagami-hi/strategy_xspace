import { type LegDraft, type LevelKind, type ReentryKind, type TrailKind, leg } from './draft'
import { type Json, choice, list, record, rupees, strings, text } from './reading'

const REENTRY_KINDS: readonly ReentryKind[] = ['re_asap', 're_asap_reverse', 're_cost', 're_cost_reverse', 're_momentum', 're_momentum_reverse']
export const REENTRY_ON = ['stop_loss', 'target', 'both'] as const
const CHECKS = ['ltp', 'touch', 'candle_close'] as const
const MOMENTA = ['pct_up', 'pct_down', 'points_up', 'points_down'] as const

export function reentryKind(value: unknown) {
  return choice(value, REENTRY_KINDS, 're_cost')
}

export function checkFrom(value: unknown) {
  const check = record(value)
  return { kind: choice(check.type, CHECKS, 'ltp'), timeframe: text(check.timeframe) || '1m' }
}

function instrumentFrom(value: unknown): Partial<LegDraft> {
  const instrument = record(value)
  if (instrument.type === 'future') {
    return { instrument: 'future', slot: choice(instrument.slot, ['current', 'mid', 'far'], 'current') }
  }
  if (instrument.type === 'equity') {
    return { instrument: 'equity' }
  }
  return { instrument: 'option', side: choice(instrument.side, ['CE', 'PE'], 'CE') }
}

function selectionFrom(selection: string): Partial<LegDraft> {
  if (selection === 'ATM') {
    return { strike: 'ATM' }
  }
  const found = /^(ITM|OTM)(.+)$/.exec(selection)
  return found ? { strike: found[1] as 'ITM' | 'OTM', steps: found[2] } : { strike: 'offset', offset: selection }
}

function chainFrom(rule: Json): Partial<LegDraft> {
  const picked = { strike: 'chain', pickedOn: text(rule.picked_on) } as const
  return rule.mode === 'exact'
    ? { ...picked, chainMode: 'exact', strikeRupees: rupees(rule.strike_paise) }
    : { ...picked, chainMode: 'offset', offset: text(rule.steps) }
}

function strikeFrom(value: unknown): Partial<LegDraft> {
  const rule = record(value)
  switch (rule.type) {
    case 'strike_type':
      return selectionFrom(text(rule.selection))
    case 'premium_range':
      return { strike: 'premium_range', premiumFrom: rupees(rule.lower_paise), premiumTo: rupees(rule.upper_paise) }
    case 'closest_premium':
      return { strike: 'closest_premium', premiumRupees: rupees(rule.target_paise), premiumDeviation: rupees(rule.max_deviation_paise) }
    case 'premium_gte':
    case 'premium_lte':
      return { strike: rule.type, premiumRupees: rupees(rule.threshold_paise) }
    case 'straddle_width':
      return {
        strike: 'straddle_width',
        widthMultiplier: text(rule.multiplier),
        widthDirection: choice(rule.direction, ['up', 'down'], 'up'),
      }
    case 'closest_delta':
      return { strike: 'closest_delta', delta: text(rule.target) }
    case 'delta_range':
      return { strike: 'delta_range', deltaFrom: text(rule.lower), deltaTo: text(rule.upper) }
    case 'exact_strike':
      return { strike: 'exact', strikeRupees: rupees(rule.strike_paise) }
    case 'chain_pick':
      return chainFrom(rule)
    default:
      return {}
  }
}

function floorFrom(value: unknown): Partial<LegDraft> {
  const floor = record(value).min_premium_paise
  return floor === null || floor === undefined ? { floorKind: 'none', floorRupees: '' } : { floorKind: 'rupees', floorRupees: rupees(floor) }
}

function levelFrom(value: unknown): { kind: LevelKind; value: string } {
  const level = record(value)
  switch (level.type) {
    case 'pct':
      return { kind: 'pct', value: text(level.value) }
    case 'points':
      return { kind: 'points', value: rupees(level.value_paise) }
    case 'premium':
      return { kind: 'premium', value: rupees(level.level_paise) }
    case 'expr_at_entry':
      return { kind: 'expr', value: text(level.expr) }
    case 'underlying':
      return { kind: 'underlying', value: rupees(level.value_paise) }
    case 'delta':
      return { kind: 'delta', value: text(level.value) }
    default:
      return { kind: 'none', value: '' }
  }
}

function stepFrom(value: unknown): { kind: Exclude<TrailKind, 'none'>; value: string } {
  const step = record(value)
  if (step.type === 'pct') {
    return { kind: 'pct', value: text(step.value) }
  }
  return { kind: step.type === 'underlying' ? 'underlying' : 'points', value: rupees(step.value_paise) }
}

function trailingFrom(value: unknown): Partial<LegDraft> {
  const trailing = record(value)
  if (trailing.x === undefined) {
    return { trailXKind: 'none', trailX: '', trailY: '' }
  }
  const x = stepFrom(trailing.x)
  const y = stepFrom(trailing.y)
  return { trailXKind: x.kind, trailX: x.value, trailYKind: y.kind, trailY: y.value }
}

export function lockFrom(value: unknown) {
  const lock = record(value)
  return {
    at: rupees(lock.lock_at_paise),
    profit: rupees(lock.lock_profit_paise),
    every: rupees(lock.trail_every_paise),
    by: rupees(lock.trail_by_paise),
  }
}

function riskFrom(value: unknown): Partial<LegDraft> {
  const risk = record(value)
  const stop = levelFrom(risk.stop_loss)
  const target = levelFrom(risk.target)
  const check = checkFrom(risk.check_on)
  const lock = lockFrom(risk.lock_and_trail)
  return {
    stopKind: stop.kind,
    stopValue: stop.value,
    targetKind: target.kind,
    targetValue: target.value,
    ...trailingFrom(risk.trailing),
    timedAfter: text(record(risk.timed_trailing).start_after),
    lockAt: lock.at,
    lockProfit: lock.profit,
    trailEvery: lock.every,
    trailBy: lock.by,
    checkOn: check.kind,
    checkTimeframe: check.timeframe,
  }
}

function reentryFrom(value: unknown): Partial<LegDraft> {
  const reentry = record(value)
  if (reentry.type === undefined) {
    return { reentryKind: 'none', reentries: '' }
  }
  return {
    reentries: text(reentry.max_count),
    reentryKind: reentryKind(reentry.type),
    reentryOn: choice(reentry.on, REENTRY_ON, 'stop_loss'),
  }
}

function momentumFrom(value: unknown): Partial<LegDraft> {
  if (value === null || value === undefined) {
    return { momentum: 'none', momentumValue: '' }
  }
  const momentum = record(value)
  const kind = choice(momentum.type, MOMENTA, 'pct_up')
  return { momentum: kind, momentumValue: kind.startsWith('points') ? rupees(momentum.value) : text(momentum.value) }
}

export function legFrom(value: unknown): LegDraft {
  const stored = record(value)
  return {
    ...leg(text(stored.id), 'CE'),
    ...instrumentFrom(stored.instrument),
    action: choice(stored.action, ['sell', 'buy'], 'sell'),
    lots: text(stored.lots),
    ...strikeFrom(stored.strike),
    ...floorFrom(stored.strike),
    ...riskFrom(stored.risk),
    ...reentryFrom(stored.reentry),
    ...momentumFrom(stored.momentum),
    onStopLazy: strings(record(stored.on_stop_loss).open_lazy),
    onTargetLazy: strings(record(stored.on_target).open_lazy),
  }
}

export function legsFrom(value: unknown) {
  return list(value).map(legFrom)
}
