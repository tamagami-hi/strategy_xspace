import type { BreakoutDraft, Draft } from './draft'
import { legWords } from './plainLeg'
import { amount, checkWords, listed, plain, rupees, said, sentence, time } from './plainParts'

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

function conditionWords({ expr, maxEntries }: Draft) {
  const when = `when ${expr.trim() === '' ? 'its expression' : expr.trim()} turns true`
  return maxEntries.trim() === '' ? when : `${when}, at most ${plain(maxEntries)} times a day`
}

function sidesWords({ sides, maxEntries }: Draft) {
  const each = sides.map(({ expr, open }) => {
    const legs = open.length === 0 ? 'no leg' : listed(open)
    return `${legs} when ${expr.trim() === '' ? 'its expression' : expr.trim()} turns true`
  })
  const when = `opening ${each.join(', or ')}`
  return maxEntries.trim() === '' ? when : `${when}, at most ${plain(maxEntries)} times a day`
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

export function entrySentence(draft: Draft) {
  const legs = draft.legs.length === 0 ? 'trade no leg' : listed(draft.legs.map(legWords))
  const when = draft.entry === 'at' ? `at ${time(draft.at)}` : `between ${time(draft.from)} and ${time(draft.to)}`
  const underlying = draft.underlying === '' ? 'an underlying not chosen yet' : draft.underlying
  return sentence(said([`${legs} on ${underlying} ${when}`, entryWait(draft)]).join(', '))
}
