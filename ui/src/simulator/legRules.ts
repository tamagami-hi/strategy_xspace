import type { LegRulesAsked, LevelAsked, ReentryOn, ReentryType, StepAsked } from '../api/types/book'

export type LevelUnit = 'none' | 'pct' | 'points' | 'underlying' | 'delta'
export type StepUnit = 'none' | 'pct' | 'points' | 'underlying'
export type ReentryChoice = ReentryOn | 'none'

export interface RulesDraft {
  stopUnit: LevelUnit
  stop: string
  targetUnit: LevelUnit
  target: string
  trailUnit: StepUnit
  trailX: string
  trailY: string
  trailAfter: string
  lockAt: string
  lockProfit: string
  trailEvery: string
  trailBy: string
  reentryOn: ReentryChoice
  reentryType: ReentryType
  reentryMost: string
}

export const LEVEL_UNITS: readonly (readonly [LevelUnit, string])[] = [
  ['none', 'None'],
  ['pct', '% of premium'],
  ['points', 'premium points'],
  ['underlying', 'underlying points'],
  ['delta', 'delta'],
]

const NO_STEP = ['none', 'None'] as const
const PREMIUM_STEPS: readonly (readonly [StepUnit, string])[] = [
  NO_STEP,
  ['pct', '% of premium'],
  ['points', 'premium points'],
]
const UNDERLYING_STEPS: readonly (readonly [StepUnit, string])[] = [NO_STEP, ['underlying', 'underlying points']]
const NO_STEPS: readonly (readonly [StepUnit, string])[] = [NO_STEP]

export const REENTRY_ON: readonly (readonly [ReentryChoice, string])[] = [
  ['none', 'No re-entry'],
  ['stop_loss', 'After a stop'],
  ['target', 'After a target'],
  ['both', 'After either'],
]

export const REENTRY_TYPES: readonly (readonly [ReentryType, string])[] = [
  ['re_asap', 'At once, the same side'],
  ['re_asap_reverse', 'At once, the other side'],
  ['re_cost', 'Back at the first entry price'],
  ['re_cost_reverse', 'Back at the first entry price, the other side'],
]

export const EMPTY_DRAFT: RulesDraft = {
  stopUnit: 'none',
  stop: '',
  targetUnit: 'none',
  target: '',
  trailUnit: 'none',
  trailX: '',
  trailY: '',
  trailAfter: '',
  lockAt: '',
  lockProfit: '',
  trailEvery: '',
  trailBy: '',
  reentryOn: 'none',
  reentryType: 're_cost',
  reentryMost: '',
}

const AMOUNT = /^\d+(\.\d+)?$/
const RUPEES = /^\d+(\.\d{1,2})?$/
const WHOLE = /^[1-9]\d*$/
const SPAN = /^\d+[smh]$/

export function stepUnits(stop: LevelUnit) {
  if (stop === 'delta') {
    return []
  }
  if (stop === 'none') {
    return NO_STEPS
  }
  return stop === 'underlying' ? UNDERLYING_STEPS : PREMIUM_STEPS
}

export function trails(stop: LevelUnit) {
  return stop !== 'delta'
}

function paise(rupees: string) {
  return Math.round(Number(rupees) * 100)
}

function rupees(value: number) {
  return (value / 100).toFixed(2)
}

type Read<T> = { value: T } | { problem: string }

function level(unit: LevelUnit, text: string, name: string): Read<LevelAsked | null> {
  const typed = text.trim()
  if (unit === 'none') {
    return { value: null }
  }
  if (typed === '') {
    return { problem: `Enter the ${name}, or choose None.` }
  }
  if (unit === 'delta') {
    const delta = Number(typed)
    return AMOUNT.test(typed) && delta > 0 && delta <= 1 ? { value: { type: 'delta', value: delta } } : { problem: `The ${name} in delta is above 0 and at most 1.` }
  }
  if (unit === 'pct') {
    return AMOUNT.test(typed) && Number(typed) > 0 ? { value: { type: 'pct', value: Number(typed) } } : { problem: `The ${name} in % is a number above 0.` }
  }
  if (!RUPEES.test(typed) || paise(typed) <= 0) {
    return { problem: `The ${name} is rupees above 0, to the paisa.` }
  }
  return { value: { type: unit, value_paise: paise(typed) } }
}

function step(unit: Exclude<StepUnit, 'none'>, text: string): StepAsked | null {
  const typed = text.trim()
  if (unit === 'pct') {
    return AMOUNT.test(typed) && Number(typed) > 0 ? { type: 'pct', value: Number(typed) } : null
  }
  return RUPEES.test(typed) && paise(typed) > 0 ? { type: unit, value_paise: paise(typed) } : null
}

function lockOf(draft: RulesDraft): Read<LegRulesAsked['risk']['lock_and_trail']> {
  const parts = [draft.lockAt, draft.lockProfit, draft.trailEvery, draft.trailBy].map((part) => part.trim())
  if (parts.every((part) => part === '')) {
    return { value: null }
  }
  if (!parts.every((part) => RUPEES.test(part))) {
    return { problem: 'Lock and trail takes all four amounts, in rupees.' }
  }
  const [at, profit, every, by] = parts.map(paise)
  return { value: { lock_at_paise: at, lock_profit_paise: profit, trail_every_paise: every, trail_by_paise: by } }
}

function trailingOf(draft: RulesDraft): Read<LegRulesAsked['risk']['trailing']> {
  const unit = draft.trailUnit
  if (unit === 'none') {
    return { value: null }
  }
  const [x, y] = [step(unit, draft.trailX), step(unit, draft.trailY)]
  return x === null || y === null ? { problem: 'Trailing takes both steps, each above 0.' } : { value: { x, y } }
}

function reentryOf(draft: RulesDraft): Read<LegRulesAsked['reentry']> {
  if (draft.reentryOn === 'none') {
    return { value: null }
  }
  const most = draft.reentryMost.trim()
  return WHOLE.test(most) ? { value: { on: draft.reentryOn, type: draft.reentryType, max_count: Number(most) } } : { problem: 'Re-entries take a whole number from 1.' }
}

export function askedOf(draft: RulesDraft): Read<LegRulesAsked> {
  const stop = level(draft.stopUnit, draft.stop, 'stop')
  const target = level(draft.targetUnit, draft.target, 'target')
  const trailing = trails(draft.stopUnit) ? trailingOf(draft) : { value: null }
  const lock = trails(draft.stopUnit) ? lockOf(draft) : { value: null }
  const after = draft.trailAfter.trim()
  const reentry = reentryOf(draft)
  for (const part of [stop, target, trailing, lock, reentry]) {
    if ('problem' in part) {
      return part
    }
  }
  if (after !== '' && !SPAN.test(after)) {
    return { problem: 'Start trailing after a whole number and s, m or h, such as 90s or 5m.' }
  }
  const value = (part: Read<unknown>) => ('value' in part ? part.value : null)
  return {
    value: {
      risk: {
        stop_loss: value(stop) as LevelAsked | null,
        target: value(target) as LevelAsked | null,
        trailing: value(trailing) as LegRulesAsked['risk']['trailing'],
        timed_trailing: after === '' ? null : { start_after: after },
        lock_and_trail: value(lock) as LegRulesAsked['risk']['lock_and_trail'],
        check_on: { type: 'ltp' },
      },
      reentry: value(reentry) as LegRulesAsked['reentry'],
    },
  }
}

function levelText(asked: LevelAsked | null): [LevelUnit, string] | null {
  if (asked === null) {
    return null
  }
  return asked.type === 'pct' || asked.type === 'delta' ? [asked.type, String(asked.value)] : [asked.type, rupees(asked.value_paise)]
}

function stepText(asked: StepAsked) {
  return asked.type === 'pct' ? String(asked.value) : rupees(asked.value_paise)
}

export function draftOf(rules: LegRulesAsked | null | undefined): RulesDraft {
  if (rules === null || rules === undefined) {
    return EMPTY_DRAFT
  }
  const { risk, reentry } = rules
  const stop = levelText(risk.stop_loss)
  const target = levelText(risk.target)
  const lock = risk.lock_and_trail
  return {
    stopUnit: stop?.[0] ?? 'none',
    stop: stop?.[1] ?? '',
    targetUnit: target?.[0] ?? 'none',
    target: target?.[1] ?? '',
    trailUnit: risk.trailing?.x.type ?? 'none',
    trailX: risk.trailing ? stepText(risk.trailing.x) : '',
    trailY: risk.trailing ? stepText(risk.trailing.y) : '',
    trailAfter: risk.timed_trailing?.start_after ?? '',
    lockAt: lock ? rupees(lock.lock_at_paise) : '',
    lockProfit: lock ? rupees(lock.lock_profit_paise) : '',
    trailEvery: lock ? rupees(lock.trail_every_paise) : '',
    trailBy: lock ? rupees(lock.trail_by_paise) : '',
    reentryOn: reentry?.on ?? 'none',
    reentryType: reentry?.type ?? 're_cost',
    reentryMost: reentry ? String(reentry.max_count) : '',
  }
}

export function withStopUnit(draft: RulesDraft, stopUnit: LevelUnit): RulesDraft {
  const units = stepUnits(stopUnit)
  const kept = units.some(([unit]) => unit === draft.trailUnit)
  const first = units.find(([unit]) => unit !== 'none')?.[0] ?? 'none'
  const trailUnit = kept ? draft.trailUnit : first
  const cleared = trails(stopUnit) ? {} : { trailX: '', trailY: '', trailAfter: '', lockAt: '', lockProfit: '', trailEvery: '', trailBy: '' }
  return { ...draft, ...cleared, stopUnit, trailUnit }
}
