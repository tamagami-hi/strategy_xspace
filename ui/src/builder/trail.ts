import type { Draft, LegDraft, LevelKind, TrailKind } from './draft'
import { type StepKind, stepKinds, trails } from './levelRules'
import { hasOverallStop } from './overallSet'
import { boundName, isBlank, number, paise } from './values'

export type ProtectMode = 'none' | 'steps' | 'lock' | 'both'
export type TrailField = 'mode' | 'x' | 'y' | 'at' | 'profit' | 'every' | 'by' | 'after'

export interface TrailProblem {
  fields: readonly TrailField[]
  message: string
}

interface LockValues {
  at: string
  profit: string
  every: string
  by: string
}

interface StepValues {
  x: string
  y: string
  xKind: Exclude<TrailKind, 'none'>
  yKind: Exclude<TrailKind, 'none'>
  names: { x: string; y: string }
}

export const PROTECT_MODES: readonly (readonly [ProtectMode, string])[] = [
  ['none', 'No'],
  ['steps', 'In steps'],
  ['lock', 'Lock a profit'],
  ['both', 'Both'],
]

const SPAN = /^\d+[smh]$/
const LOCK_FIELDS = ['at', 'profit', 'every', 'by'] as const
const LOCK_NAMES: Record<(typeof LOCK_FIELDS)[number], string> = {
  at: 'The profit that starts the lock',
  profit: 'The profit kept',
  every: 'The further profit',
  by: 'The extra profit kept',
}
const LEG_STEPS = { x: "The premium's move", y: "The stop's move" }
const OVERALL_STEPS = { x: "The MTM's rise", y: "The stop's move" }
const NO_STEPS: Pick<LegDraft, 'trailXKind' | 'trailX' | 'trailY'> = { trailXKind: 'none', trailX: '', trailY: '' }
const NO_LOCK: Pick<LegDraft, 'lockAt' | 'lockProfit' | 'trailEvery' | 'trailBy'> = { lockAt: '', lockProfit: '', trailEvery: '', trailBy: '' }
const NO_OVERALL_LOCK: Pick<Draft, 'overallLockAt' | 'overallLockProfit' | 'overallTrailEvery' | 'overallTrailBy'> = {
  overallLockAt: '',
  overallLockProfit: '',
  overallTrailEvery: '',
  overallTrailBy: '',
}

function modeOf(steps: boolean, lock: boolean): ProtectMode {
  if (steps) {
    return lock ? 'both' : 'steps'
  }
  return lock ? 'lock' : 'none'
}

export function hasSteps(mode: ProtectMode) {
  return mode === 'steps' || mode === 'both'
}

export function hasLock(mode: ProtectMode) {
  return mode === 'lock' || mode === 'both'
}

function amountOf(kind: TrailKind, text: string) {
  return kind === 'pct' ? number(text) : paise(text)
}

type Least = 'above_zero' | 'zero'
type Amount = readonly [field: TrailField, name: string, text: string, kind: TrailKind, least: Least]

function amountProblem(name: string, value: number | string | null, least: Least): string | null {
  if (typeof value === 'string') {
    return `${name} must be a number, such as 20 or 20.5.`
  }
  if (value === null || value > 0 || (least === 'zero' && value === 0)) {
    return null
  }
  return least === 'zero' ? `${name} must be 0 or more.` : `${name} must be above 0.`
}

function eachAmount(amounts: readonly Amount[]): TrailProblem[] {
  return amounts.flatMap(([field, name, text, kind, least]) => {
    if (boundName(text) !== null) {
      return []
    }
    const message = amountProblem(name, amountOf(kind, text), least)
    return message === null ? [] : [{ fields: [field], message }]
  })
}

function blanks(fields: readonly TrailField[], texts: readonly string[], message: string): TrailProblem[] {
  const missing = fields.filter((_, index) => isBlank(texts[index]))
  return missing.length === 0 ? [] : [{ fields: missing, message }]
}

function stepProblems({ x, y, xKind, yKind, names }: StepValues): TrailProblem[] {
  return [
    ...blanks(['x', 'y'], [x, y], 'Fill in both amounts of the steps.'),
    ...eachAmount([
      ['x', names.x, x, xKind, 'above_zero'],
      ['y', names.y, y, yKind, 'above_zero'],
    ]),
  ]
}

function orderProblem({ at, profit }: LockValues): TrailProblem[] {
  const [start, kept] = [paise(at), paise(profit)]
  if (typeof start !== 'number' || typeof kept !== 'number' || kept <= start) {
    return []
  }
  return [{ fields: ['profit'], message: "The profit kept can't be more than the profit that starts the lock." }]
}

function lockProblems(lock: LockValues): TrailProblem[] {
  const texts = LOCK_FIELDS.map((field) => lock[field])
  const least = (field: (typeof LOCK_FIELDS)[number]): Least => (field === 'profit' ? 'zero' : 'above_zero')
  const amounts = LOCK_FIELDS.map((field): Amount => [field, LOCK_NAMES[field], lock[field], 'points', least(field)])
  const missing = blanks(LOCK_FIELDS, texts, 'Fill in all four amounts to lock a profit.')
  return [...missing, ...eachAmount(amounts), ...orderProblem(lock)]
}

function stopProblem(isNeeded: boolean, message: string): TrailProblem[] {
  return isNeeded ? [{ fields: ['mode'], message }] : []
}

function legLock(each: LegDraft): LockValues {
  return { at: each.lockAt, profit: each.lockProfit, every: each.trailEvery, by: each.trailBy }
}

export function legMode(each: LegDraft): ProtectMode {
  const { lockAt, lockProfit, trailEvery, trailBy } = each
  return modeOf(each.trailXKind !== 'none', !isBlank(lockAt, lockProfit, trailEvery, trailBy))
}

function fitted(stop: LevelKind, kind: StepKind): StepKind {
  const kinds = stepKinds(stop)
  return kinds.length === 0 || kinds.includes(kind) ? kind : kinds[0]
}

function fittedY(each: LegDraft, stop: LevelKind): Partial<LegDraft> {
  const trailYKind = fitted(stop, each.trailYKind)
  return trailYKind === each.trailYKind ? {} : { trailYKind }
}

export function legModePatch(each: LegDraft, mode: ProtectMode): Partial<LegDraft> {
  const kind = fitted(each.stopKind, each.trailXKind === 'none' ? each.trailYKind : each.trailXKind)
  const steps = hasSteps(mode) ? { trailXKind: kind, ...fittedY(each, each.stopKind) } : NO_STEPS
  const lock = hasLock(mode) ? {} : NO_LOCK
  return mode === 'none' ? { ...steps, ...lock, timedAfter: '' } : { ...steps, ...lock }
}

export function stopKindPatch(each: LegDraft, stopKind: LevelKind): Partial<LegDraft> {
  if (!trails(stopKind)) {
    return { stopKind, ...NO_STEPS, ...NO_LOCK, timedAfter: '' }
  }
  const trailXKind = each.trailXKind === 'none' ? 'none' : fitted(stopKind, each.trailXKind)
  return { stopKind, trailXKind, ...fittedY(each, stopKind) }
}

function delayProblem(text: string): TrailProblem[] {
  if (isBlank(text) || boundName(text.trim()) !== null || SPAN.test(text.trim())) {
    return []
  }
  return [{ fields: ['after'], message: 'Start only after takes a whole number and s, m or h: 90s, 5m or 2h.' }]
}

export function legProblems(each: LegDraft, mode: ProtectMode = legMode(each)): TrailProblem[] {
  if (mode === 'none') {
    return []
  }
  const xKind = each.trailXKind === 'none' ? each.trailYKind : each.trailXKind
  const steps = { x: each.trailX, y: each.trailY, xKind, yKind: each.trailYKind, names: LEG_STEPS }
  return [
    ...stopProblem(hasSteps(mode) && each.stopKind === 'none', 'Steps move the stop-loss; set a stop-loss first.'),
    ...(hasSteps(mode) ? stepProblems(steps) : []),
    ...(hasLock(mode) ? lockProblems(legLock(each)) : []),
    ...delayProblem(each.timedAfter),
  ]
}

function overallLock(draft: Draft): LockValues {
  return { at: draft.overallLockAt, profit: draft.overallLockProfit, every: draft.overallTrailEvery, by: draft.overallTrailBy }
}

export function overallMode(draft: Draft): ProtectMode {
  const lock = overallLock(draft)
  return modeOf(!isBlank(draft.overallTrailX, draft.overallTrailY), !isBlank(lock.at, lock.profit, lock.every, lock.by))
}

export function overallModePatch(mode: ProtectMode): Partial<Draft> {
  const steps = hasSteps(mode) ? {} : { overallTrailX: '', overallTrailY: '' }
  return hasLock(mode) ? steps : { ...steps, ...NO_OVERALL_LOCK }
}

export function overallProblems(draft: Draft, mode: ProtectMode = overallMode(draft)): TrailProblem[] {
  const steps = { x: draft.overallTrailX, y: draft.overallTrailY, xKind: 'points', yKind: 'points', names: OVERALL_STEPS } as const
  return [
    ...stopProblem(hasSteps(mode) && !hasOverallStop(draft), 'Steps move the overall stop-loss; set an overall stop-loss first.'),
    ...(hasSteps(mode) ? stepProblems(steps) : []),
    ...(hasLock(mode) ? lockProblems(overallLock(draft)) : []),
  ]
}

export function legsWithProblems(legs: readonly LegDraft[]) {
  return legs.some((each) => legProblems(each).length > 0)
}
