import { type Draft, type OverallKind, boundName } from './draft'
import { checkWords, isUnset, listed, lockWords, percent, plain, reentryWords, rupees, said, time } from './plainParts'

const HYBRID = { protect_profit: 'a hybrid stop that protects profit', cut_loss: 'a hybrid stop that cuts loss' }

const BREAKEVEN = {
  none: null,
  all_legs: "once a leg's stop is hit, every other leg's stop moves to its entry",
  sl_legs_only: "once a leg's stop is hit, the stop of every other leg that has one moves to its entry",
}

function level(kind: 'none' | OverallKind, text: string, what: 'stop' | 'target') {
  if (kind === 'none' || isUnset(text)) {
    return null
  }
  if (boundName(text) !== null) {
    return `an overall ${what} at ${plain(text)}`
  }
  const of = kind === 'mtm' ? `${rupees(text)} of MTM ${what === 'stop' ? 'loss' : 'profit'}` : `${percent(text)} of the combined premium`
  return `an overall ${what} at ${of}`
}

function hybridWords(draft: Draft) {
  if (draft.hybridMode === 'none') {
    return null
  }
  const set = (text: string, words: string) => (isUnset(text) ? null : words)
  const settings = said([
    set(draft.hybridActivation, `activation ${percent(draft.hybridActivation)}`),
    set(draft.hybridBase, `base ${rupees(draft.hybridBase)}`),
    set(draft.hybridHard, `hard ${rupees(draft.hybridHard)}`),
    draft.hybridMode === 'cut_loss' ? set(draft.hybridScaling, `scaling ${rupees(draft.hybridScaling)}`) : null,
    draft.hybridTrail ? `trailing ${rupees(draft.hybridTrailDistance)} above the premium` : null,
  ])
  return settings.length === 0 ? HYBRID[draft.hybridMode] : `${HYBRID[draft.hybridMode]} (${settings.join(', ')})`
}

function trailWords({ overallTrailX: x, overallTrailY: y }: Draft) {
  return isUnset(x, y) ? null : `the overall stop trails ${rupees(y)} for every ${rupees(x)}`
}

function limitWords({ dailyMaxLoss: loss, dailyMaxProfit: profit }: Draft) {
  const ends = said([isUnset(loss) ? null : `${rupees(loss)} of loss`, isUnset(profit) ? null : `${rupees(profit)} of profit`])
  return ends.length === 0 ? null : `the day ends at ${listed(ends, 'or')}`
}

function reentry(draft: Draft) {
  const words = reentryWords(draft.overallReentryKind, draft.overallReentryOn, draft.overallReentries, 'its overall')
  return words && `the whole strategy ${words}`
}

function protectWords(draft: Draft) {
  const lock = lockWords(draft.overallLockAt, draft.overallLockProfit, draft.overallTrailEvery, draft.overallTrailBy)
  return [trailWords(draft), lock && `the MTM locks ${lock}`]
}

function moreWords(draft: Draft) {
  const check = checkWords(draft.overallCheckOn, draft.overallCheckTimeframe)
  return [
    limitWords(draft),
    check && `the MTM is checked ${check}`,
    reentry(draft),
    draft.squareOff === 'complete' ? "a leg's stop or target squares off every leg" : null,
    BREAKEVEN[draft.trailToBreakeven],
  ]
}

export function overallRules(draft: Draft): string[] {
  return said([...protectWords(draft), ...moreWords(draft)])
}

export function overallLevels(draft: Draft): string | null {
  const named = said([
    level(draft.overallStopKind, draft.overallStop, 'stop'),
    level(draft.overallTargetKind, draft.overallTarget, 'target'),
    hybridWords(draft),
  ])
  return named.length === 0 ? null : listed(named)
}

export function moreOverall(draft: Draft): string[] {
  return said([hybridWords(draft), ...moreWords(draft)])
}

export function lastReentry(draft: Draft): string | null {
  return isUnset(draft.noReentryAfter) ? null : `no re-entry after ${time(draft.noReentryAfter)}`
}
