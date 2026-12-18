import { type LegDraft, type LevelKind, boundName } from './draft'
import type { StepKind } from './levelRules'
import { amount, checkWords, isUnset, listed, lockWords, plain, reentryWords, rupees, said } from './plainParts'
import { legMode } from './trail'

const MOMENTA = {
  pct_up: ['rise', 'pct'],
  pct_down: ['fall', 'pct'],
  points_up: ['rise', 'points'],
  points_down: ['fall', 'points'],
} as const

function lots(text: string) {
  return text.trim() === '1' ? '1 lot' : `${plain(text)} lots`
}

function awayFromAtm({ offset, side }: LegDraft) {
  return `ATM ${offset.startsWith('-') ? '−' : '+'} ${plain(offset.replace(/^[-+]/, ''))} ${side}`
}

function priceRule(each: LegDraft) {
  switch (each.strike) {
    case 'premium_range':
      return `priced ${rupees(each.premiumFrom)} to ${rupees(each.premiumTo)}`
    case 'closest_premium':
      return each.premiumDeviation.trim() === ''
        ? `closest to ${rupees(each.premiumRupees)}`
        : `closest to ${rupees(each.premiumRupees)}, at most ${rupees(each.premiumDeviation)} off`
    case 'premium_gte':
      return `priced at least ${rupees(each.premiumRupees)}`
    case 'premium_lte':
      return `priced at most ${rupees(each.premiumRupees)}`
    case 'straddle_width':
      return `at ${plain(each.widthMultiplier)} × the straddle ${each.widthDirection}`
    case 'closest_delta':
      return `of delta closest to ${plain(each.delta)}`
    default:
      return `of delta ${plain(each.deltaFrom)} to ${plain(each.deltaTo)}`
  }
}

function strikeRule(each: LegDraft) {
  switch (each.strike) {
    case 'ATM':
      return `ATM ${each.side}`
    case 'ITM':
    case 'OTM':
      return `${each.strike} ${plain(each.steps)} ${each.side}`
    case 'offset':
      return awayFromAtm(each)
    case 'exact':
      return `${rupees(each.strikeRupees)} ${each.side}`
    case 'chain':
      return `${each.chainMode === 'exact' ? `${rupees(each.strikeRupees)} ${each.side}` : awayFromAtm(each)} picked on the chain`
    default:
      return `${each.side} ${priceRule(each)}`
  }
}

function floorWords({ instrument, floorKind, floorRupees }: LegDraft) {
  return instrument === 'option' && floorKind === 'rupees' ? `, waiting while it is priced under ${rupees(floorRupees)}` : ''
}

export function legWords(each: LegDraft) {
  const what = each.instrument === 'option' ? strikeRule(each) : each.instrument === 'future' ? `of the ${each.slot} future` : 'of the equity'
  return `${each.action} ${lots(each.lots)} ${what}${floorWords(each)}`
}

function level(kind: LevelKind, text: string, what: 'stop' | 'target') {
  const name = boundName(text)
  if (kind === 'none') {
    return null
  }
  if (name !== null) {
    return `a ${what} at parameter ${name}`
  }
  if (isUnset(text)) {
    return `an unset ${what}`
  }
  const amounts: Record<Exclude<LevelKind, 'none'>, string> = {
    pct: `a ${text}% ${what}`,
    points: `a ₹${text} ${what}`,
    premium: `a ${what} at ₹${text} premium`,
    expr: `a ${what} at ${text}`,
    underlying: `a ${what} on a ₹${text} move of the underlying ${what === 'stop' ? 'against it' : 'in its favour'}`,
    delta: `a ${what} at delta ${text}`,
  }
  return amounts[kind]
}

function perUnit(kind: StepKind, text: string) {
  return kind === 'pct' ? amount(kind, text) : `${amount(kind, text)} a unit`
}

function trailing(each: LegDraft) {
  if (each.trailXKind === 'none') {
    return null
  }
  if (each.trailXKind === 'underlying') {
    return `a stop trailing ${rupees(each.trailY)} for every ${rupees(each.trailX)} move of the underlying`
  }
  return `a stop trailing ${perUnit(each.trailYKind, each.trailY)} for every ${amount(each.trailXKind, each.trailX)} move`
}

export function legRisk(each: LegDraft) {
  const lock = lockWords(each.lockAt, each.lockProfit, each.trailEvery, each.trailBy)
  const named = said([
    level(each.stopKind, each.stopValue, 'stop'),
    level(each.targetKind, each.targetValue, 'target'),
    trailing(each),
    lock && `a per-unit lock of ${lock}`,
  ])
  return named.length === 0 ? 'no stop or target' : listed(named)
}

function momentumWords({ momentum, momentumValue }: LegDraft) {
  if (momentum === 'none') {
    return null
  }
  const [way, kind] = MOMENTA[momentum]
  return `waits for its premium to ${way} ${amount(kind, momentumValue)}`
}

function opens(lazy: readonly string[], at: string) {
  return lazy.length === 0 ? null : `opens ${listed(lazy)} at its ${at}`
}

export function legActs(each: LegDraft): string[] {
  const check = checkWords(each.checkOn, each.checkTimeframe)
  const delayed = legMode(each) !== 'none' && !isUnset(each.timedAfter)
  return said([
    delayed ? `trails and locks only from ${each.timedAfter.trim()} after its entry` : null,
    check && `checks its levels ${check}`,
    momentumWords(each),
    reentryWords(each.reentryKind, each.reentryOn, each.reentries, 'its'),
    opens(each.onStopLazy, 'stop'),
    opens(each.onTargetLazy, 'target'),
  ])
}

export function legHolds(each: LegDraft) {
  return [legRisk(each), ...legActs(each)].join(', ')
}

function reentersOf(each: LegDraft) {
  return each.reentryKind !== 'none'
}

export function anyReenters(legs: readonly LegDraft[]) {
  return legs.some(reentersOf)
}

export function legsRisk(legs: readonly LegDraft[]) {
  const holds = legs.map(legHolds)
  const same = holds.length > 0 && holds.every((each) => each === holds[0])
  if (!same) {
    return legs.map((each, index) => `leg ${each.id}: ${holds[index]}`)
  }
  const acts = legActs(legs[0])
  return said([`${legRisk(legs[0])} on each leg`, acts.length === 0 ? null : `each leg ${listed(acts)}`])
}

export function lazySentences(legs: readonly LegDraft[]) {
  return legs.map((each) => `lazy leg ${each.id}: ${legWords(each)}, ${legHolds(each)}`)
}
