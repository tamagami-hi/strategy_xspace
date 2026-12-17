import type { LegReading, LegRuleEvent, LegRuleState } from '../api/types/book'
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

export function stopWords(state: LegRuleState) {
  if (state.stop_delta !== null) {
    return `Stop at delta ${state.stop_delta}`
  }
  const parts = [
    state.stop_paise === null ? null : `premium ${money(state.stop_paise)}`,
    state.stop_underlying_paise === null ? null : `underlying ${money(state.stop_underlying_paise)}`,
  ].filter((part) => part !== null)
  return parts.length === 0 ? 'No stop' : `Stop at ${parts.join(' and ')}`
}

export function targetWords(state: LegRuleState) {
  if (state.target_delta !== null) {
    return `Target at delta ${state.target_delta}`
  }
  if (state.target_paise !== null) {
    return `Target at premium ${money(state.target_paise)}`
  }
  return state.target_underlying_paise === null ? 'No target' : `Target at underlying ${money(state.target_underlying_paise)}`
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
  if (event.kind === 'reentry') {
    return `${at} re-entered as leg ${event.leg}, ${event.side === 'buy' ? 'bought' : 'sold'}${price}`
  }
  return `${at} refused: ${event.words ?? event.code}`
}
