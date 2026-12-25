import type { LegReading, LegRuleEvent, LegRuleState, LegRulesAsked, LevelAsked, LockAsked, StepAsked } from '../api/types/book'
import { eventName } from '../format/events'
import { formatRupees } from '../format/rupees'
import { istSeconds, istTime } from '../format/time'
import type { LevelUnit } from './legRules'

export const READINGS_WHY =
  'Minute candles keep only open, high, low and close, so a price can cross a level inside the minute and be back by its close. The simulator acts on the high and low, the adverse one first, the safer reading; the close shows what a close-only rule would have done.'

const REASONS: Record<string, string> = {
  stop: 'stop',
  target: 'target',
  trail: 'trailed stop',
  manual: 'by hand',
}

function money(paise: number) {
  return formatRupees(Math.round(paise))
}

export function actedWords(reading: LegReading) {
  return reading.acted_ts === null ? 'High/low, worst first: not hit' : `High/low, worst first: hit at ${istTime(reading.acted_ts)}`
}

export function closeWords(reading: LegReading) {
  return reading.close_ts === null ? 'Close: not hit' : `Close: hit at ${istTime(reading.close_ts)}`
}

const UNJUDGED = "on the underlying: its price at the leg's entry is not known, so it is never judged"

function isUnjudged(state: LegRuleState, set: LevelAsked | null | undefined, level: number | null) {
  return state.leg !== null && set?.type === 'underlying' && level === null
}

export function stopWords(state: LegRuleState, set?: LevelAsked | null) {
  if (isUnjudged(state, set, state.stop_underlying_paise)) {
    return `Stop ${UNJUDGED}`
  }
  if (state.stop_delta !== null) {
    return `Stop at delta ${state.stop_delta}`
  }
  const parts = [
    state.stop_paise === null ? null : `premium ${money(state.stop_paise)}`,
    state.stop_underlying_paise === null ? null : `underlying ${money(state.stop_underlying_paise)}`,
  ].filter((part) => part !== null)
  return parts.length === 0 ? 'No stop' : `Stop at ${parts.join(' and ')}`
}

export function targetWords(state: LegRuleState, set?: LevelAsked | null) {
  if (isUnjudged(state, set, state.target_underlying_paise)) {
    return `Target ${UNJUDGED}`
  }
  if (state.target_delta !== null) {
    return `Target at delta ${state.target_delta}`
  }
  if (state.target_paise !== null) {
    return `Target at premium ${money(state.target_paise)}`
  }
  return state.target_underlying_paise === null ? 'No target' : `Target at underlying ${money(state.target_underlying_paise)}`
}

function stepWords(step: StepAsked) {
  if (step.type === 'pct') {
    return `${step.value}% of premium`
  }
  return `${step.type === 'points' ? 'premium' : 'underlying'} ${money(step.value_paise)}`
}

function lockWords(lock: LockAsked) {
  const kept = `once the premium is ${money(lock.lock_at_paise)} in its favour the stop keeps ${money(lock.lock_profit_paise)} a unit`
  return `${kept}, then ${money(lock.trail_by_paise)} more for each further ${money(lock.trail_every_paise)}`
}

export function trailWords(risk: LegRulesAsked['risk']) {
  const parts = [
    risk.trailing === null ? null : `each ${stepWords(risk.trailing.x)} in its favour moves the stop ${stepWords(risk.trailing.y)}`,
    risk.lock_and_trail === null ? null : lockWords(risk.lock_and_trail),
  ].filter((part) => part !== null)
  if (parts.length === 0) {
    return 'No trail'
  }
  const start = risk.timed_trailing === null ? '' : `, from ${risk.timed_trailing.start_after} after entry`
  return `Trail: ${parts.join('; ')}${start}`
}

export function distanceWords(unit: LevelUnit, level: number | null, now: number | null, entry: number) {
  if (level === null || now === null) {
    return null
  }
  if (unit === 'delta') {
    return null
  }
  const away = Math.abs(level - now)
  return unit === 'pct' ? `${((away / entry) * 100).toFixed(2)}% of premium away` : `${money(away)} away`
}

export function reentryWords(state: LegRuleState) {
  const left = state.reentries_left === null ? '' : `, ${state.reentries_left} left`
  const waiting = state.waiting === null ? '' : `; waiting to re-enter (${state.waiting.replaceAll('_', ' ')})`
  return `${state.reentries} re-entries${left}${waiting}`
}

export function eventWords(event: LegRuleEvent) {
  const at = istSeconds(event.ts)
  const price = event.price_paise === undefined ? '' : ` at ${money(event.price_paise)}`
  if (event.kind === 'exit') {
    return `${at} leg ${event.leg} exited by its ${REASONS[event.reason ?? ''] ?? event.reason}${price}`
  }
  if (event.kind === 'exit_awaits_price') {
    const spot = event.spot_paise == null ? '' : `, underlying ${money(event.spot_paise)}`
    return `${at} leg ${event.leg}, ${REASONS[event.reason ?? ''] ?? event.reason}${spot}. ${eventName(event.kind)}`
  }
  if (event.kind === 'reentry') {
    return `${at} re-entered as leg ${event.leg}, ${event.side === 'buy' ? 'bought' : 'sold'}${price}`
  }
  return `${at} refused: ${event.words ?? event.code}`
}
