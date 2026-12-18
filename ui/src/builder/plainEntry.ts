import type { BreakoutDraft, Draft, SideDraft } from './draft'
import { legWords } from './plainLeg'
import { amount, checkWords, isUnset, listed, percent, plain, rupees, said, sentence, time } from './plainParts'

const OWN_BOOK =
  'each side keeps its own book: at its entry the overall stop, target, trail and lock start afresh, and an overall stop or target ends only that book'

function rangeSource(breakout: BreakoutDraft) {
  if (breakout.source === 'future') {
    return ` of the ${breakout.sourceSlot} future`
  }
  return breakout.source === 'leg' ? ` of leg ${breakout.sourceLeg || 'unset'}` : ''
}

function drawnOn({ kind, rangeDays }: BreakoutDraft) {
  if (kind === 'btst') {
    return 'drawn on the previous day'
  }
  return kind === 'positional' ? `drawn on the previous ${plain(rangeDays)} days` : null
}

function opening(side: string, legs: readonly string[]) {
  return legs.length === 0 ? null : `the ${side} opening ${listed(legs)}`
}

export function moreBreakout(breakout: BreakoutDraft): string[] {
  const check = checkWords(breakout.checkOn, breakout.checkTimeframe)
  return said([
    breakout.bufferKind === 'none' ? null : `past a buffer of ${amount(breakout.bufferKind, breakout.buffer)}`,
    check && `checked ${check}`,
    opening('high', breakout.onHigh),
    opening('low', breakout.onLow),
    breakout.stopAtRange ? 'with a stop at the opposite end of the range' : null,
  ])
}

function breakoutWords(breakout: BreakoutDraft) {
  const end = breakout.side === 'either' ? 'either end' : `the ${breakout.side}`
  const range = `on a breakout of ${end} of the ${time(breakout.start)} to ${time(breakout.end)} range${rangeSource(breakout)}`
  return [range, ...said([drawnOn(breakout)]), ...moreBreakout(breakout)].join(', ')
}

function aDay(count: string) {
  return Number(count) === 1 ? 'at most once a day' : `at most ${plain(count)} times a day`
}

function capped(when: string, maxEntries: string) {
  return isUnset(maxEntries) ? when : `${when}, ${aDay(maxEntries)}`
}

function conditionWords({ expr, maxEntries }: Draft) {
  return capped(`when ${expr.trim() === '' ? 'its expression' : expr.trim()} turns true`, maxEntries)
}

function sidesWords({ sides, maxEntries }: Draft) {
  const each = sides.map(({ expr, open }) => {
    const legs = open.length === 0 ? 'no leg' : listed(open)
    return `${legs} when ${expr.trim() === '' ? 'its expression' : expr.trim()} turns true`
  })
  return capped(`opening ${each.join(', or ')}`, maxEntries)
}

function ownStop({ stopKind, stop }: SideDraft) {
  if (stopKind === 'none' || isUnset(stop)) {
    return null
  }
  return stopKind === 'mtm' ? `stops at ${rupees(stop)} of its own MTM loss` : `stops at ${percent(stop)} of its own combined premium`
}

function sideWords(side: SideDraft, index: number) {
  const exprs = side.exits.map(({ expr }) => expr.trim()).filter((expr) => expr !== '')
  const own = said([
    isUnset(side.maxEntries) ? null : `enters ${aDay(side.maxEntries)}`,
    exprs.length === 0 ? null : `closes its legs when ${listed(exprs, 'or')} holds`,
    ownStop(side),
  ])
  return `side ${index + 1} ${own.length === 0 ? 'has no cap or exit condition of its own' : listed(own)}`
}

export function bookSentences(draft: Draft): string[] {
  if (draft.entryKind !== 'condition_sides' || draft.books !== 'per_side') {
    return []
  }
  return [OWN_BOOK, ...draft.sides.map(sideWords)].map(sentence)
}

function entryWait(draft: Draft): string | null {
  switch (draft.entryKind) {
    case 'momentum':
      return "once each leg's momentum is met"
    case 'overall_momentum':
      return `once the combined premium moves ${draft.overallMove === 'points_up' ? 'up' : 'down'} by ${rupees(draft.overallMoveRupees)}`
    case 'range_breakout':
      return breakoutWords(draft.breakout)
    case 'condition':
      return conditionWords(draft)
    case 'condition_sides':
      return sidesWords(draft)
    default:
      return null
  }
}

function oneWords({ oneAtATime, oneMaxEntries }: Draft) {
  return oneAtATime ? `one position at a time, the richest premium first, up to ${plain(oneMaxEntries)} entries` : null
}

function barWords({ decideOnBars }: Draft) {
  return decideOnBars === 'none' ? null : `deciding each entry at a ${decideOnBars} bar's close on its close prices`
}

export function entrySentence(draft: Draft) {
  const legs = draft.legs.length === 0 ? 'trade no leg' : listed(draft.legs.map(legWords))
  const when = draft.entry === 'at' ? `at ${time(draft.at)}` : `between ${time(draft.from)} and ${time(draft.to)}`
  const underlying = draft.underlying === '' ? 'an underlying not chosen yet' : draft.underlying
  return sentence(said([`${legs} on ${underlying} ${when}`, entryWait(draft), oneWords(draft), barWords(draft)]).join(', '))
}
