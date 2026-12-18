import type { Draft, LegDraft, TrailKind } from './draft'
import { GAP, isUnset, sentence } from './plainParts'
import { type ProtectMode, hasLock, hasSteps } from './trail'
import { boundName, paise } from './values'

const RUPEES = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 2 })
const PER_UNIT = ' (per unit; × lot size × lots for rupees)'

const SIDES = {
  sell: { who: 'Sold', moves: 'falls', from: 'below', stop: 'lower' },
  buy: { who: 'Bought', moves: 'rises', from: 'above', stop: 'higher' },
} as const

interface Kept {
  profit: string
  every: string
  by: string
  unit: string
}

function named(text: string, shown: (text: string) => string) {
  const name = boundName(text)
  if (name !== null) {
    return `parameter ${name}`
  }
  return shown(isUnset(text) ? GAP : text.trim())
}

function rupeeAmount(text: string) {
  return named(text, (each) => {
    const value = paise(each)
    return `₹${typeof value === 'number' ? RUPEES.format(value / 100) : each}`
  })
}

function stepAmount(kind: Exclude<TrailKind, 'none'>, text: string) {
  return kind === 'pct' ? named(text, (each) => `${each}% of the entry price`) : rupeeAmount(text)
}

function lockWords(reached: string, { profit, every, by, unit }: Kept) {
  return `${reached}, the stop moves to keep ${rupeeAmount(profit)}${unit}, then ${rupeeAmount(by)} more for every further ${rupeeAmount(every)}`
}

function together(mode: ProtectMode, steps: string, lock: string) {
  const parts = [...(hasSteps(mode) ? [steps] : []), ...(hasLock(mode) ? [lock] : [])]
  return parts.length > 1 ? [...parts, 'the tighter stop wins'].join('; ') : parts.join('')
}

export function legTrailSentence(each: LegDraft, mode: ProtectMode): string | null {
  if (mode === 'none') {
    return null
  }
  const side = SIDES[each.action]
  const xKind = each.trailXKind === 'none' ? each.trailYKind : each.trailXKind
  const x = stepAmount(xKind, each.trailX)
  const y = stepAmount(each.trailYKind, each.trailY)
  const steps =
    xKind === 'underlying'
      ? `each time the underlying moves a further ${x} in the leg's favour, the stop on the underlying moves ${y} closer`
      : `each time the premium ${side.moves} a further ${x}, the stop moves ${y} ${side.stop}`
  const reached = `once the premium is ${rupeeAmount(each.lockAt)} ${side.from} entry`
  const lock = lockWords(reached, { profit: each.lockProfit, every: each.trailEvery, by: each.trailBy, unit: ' a unit' })
  const inRupees = hasLock(mode) || xKind === 'points' || each.trailYKind === 'points'
  const delay = isUnset(each.timedAfter) ? '' : `, from ${named(each.timedAfter, (span) => span)} after entry`
  return `${side.who}${delay}: ${together(mode, steps, lock)}${inRupees ? PER_UNIT : ''}.`
}

export function overallTrailSentence(draft: Draft, mode: ProtectMode): string | null {
  if (mode === 'none') {
    return null
  }
  const reaches = `for every ${rupeeAmount(draft.overallTrailX)} of profit the strategy reaches`
  const steps = `${reaches}, the overall stop moves ${rupeeAmount(draft.overallTrailY)} up`
  const reached = `when the strategy is ${rupeeAmount(draft.overallLockAt)} in profit`
  const lock = lockWords(reached, { profit: draft.overallLockProfit, every: draft.overallTrailEvery, by: draft.overallTrailBy, unit: '' })
  return sentence(together(mode, steps, lock))
}
