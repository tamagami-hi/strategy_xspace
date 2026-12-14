import { type Draft, WEEKDAYS, boundName, straddle } from './draft'
import { bookSentences, entrySentence } from './plainEntry'
import { anyReenters, lazySentences, legsRisk } from './plainLeg'
import { lastReentry, overallLevels, overallRules } from './plainOverall'
import { listed, plain, said, sentence, time } from './plainParts'
import { words } from './values'

const SHORTEST_RUN = 3

function riskSentences(draft: Draft) {
  const risks = said([...legsRisk(draft.legs), overallLevels(draft), ...overallRules(draft)])
  return risks.length === 0 ? [] : [sentence(risks.join('; '))]
}

function reenters(draft: Draft) {
  const legs = [...draft.legs, ...draft.lazyLegs]
  return anyReenters(legs) || draft.overallReentryKind !== 'none' || draft.lazyLegs.length > 0
}

function conditionWords(draft: Draft) {
  const exprs = draft.exits.map((each) => each.expr.trim()).filter((expr) => expr !== '')
  return exprs.length === 0 ? null : `or when ${listed(exprs, 'or')} holds`
}

function exitSentence(draft: Draft) {
  const holds = {
    intraday: `exits at ${time(draft.exitTime)}`,
    btst: `exits the next day at ${time(draft.exitNextDayAt)}`,
    positional: `enters at DTE ${plain(draft.entryDte)} and exits at DTE ${plain(draft.exitDte)} at ${time(draft.exitAt)}`,
  }
  return sentence(said([holds[draft.holding], conditionWords(draft), reenters(draft) ? lastReentry(draft) : null]).join(', '))
}

export function sessionWords(draft: Draft): string | null {
  const start = straddle()
  const usual = draft.sessionStart === start.sessionStart && draft.sessionEnd === start.sessionEnd
  return usual ? null : `decides only between ${time(draft.sessionStart)} and ${time(draft.sessionEnd)}`
}

function dteWords(draft: Draft) {
  if (draft.dteEvery) {
    return 'every DTE'
  }
  const numbers = [...new Set([...draft.dte, ...words(draft.dteMore).map(Number)])].sort((one, two) => one - two)
  const run = numbers.length >= SHORTEST_RUN && numbers.every((each, index) => index === 0 || each === numbers[index - 1] + 1)
  const sessions = draft.dteBasis === 'session' ? ' in trading sessions' : ''
  return `DTE ${run ? `${numbers[0]} to ${numbers[numbers.length - 1]}` : listed(numbers.map(String))}${sessions}`
}

export function moreFilters(draft: Draft): string[] {
  const regimes = Object.entries(draft.regimes)
    .filter(([, kept]) => kept.length > 0)
    .map(([regime, kept]) => `${regime.replaceAll('_', ' ')} ${listed(kept, 'or')}`)
  const excluded = words(draft.excludedDates).length
  return excluded === 0 ? regimes : [...regimes, `${excluded} ${excluded === 1 ? 'date' : 'dates'} left out`]
}

function filterSentence(draft: Draft) {
  const days = draft.weekdays.length === WEEKDAYS.length ? 'every weekday' : `on ${listed(draft.weekdays)}`
  const at = draft.vixAt === 'entry' ? 'the entry' : "the day's open"
  const vix = draft.vixOp === 'off' ? [] : [`when India VIX is ${draft.vixOp} ${plain(draft.vixValue)} at ${at}`]
  return sentence(`on ${[dteWords(draft), days, ...vix, ...moreFilters(draft)].join(', ')}`)
}

export function choiceWords(draft: Draft) {
  const price = draft.selectionPrice === 'mid' ? 'the mid' : 'LTP'
  const unresolved = draft.onUnresolved === 'skip_leg' ? 'is skipped' : 'skips the day'
  const chosen = `strikes are chosen by ${price}; a leg that cannot be resolved ${unresolved}`
  if (draft.unfilledCancel.trim() === '') {
    return chosen
  }
  return `${chosen}; an entry with a leg unfilled after ${plain(draft.unfilledCancel)} seconds is cancelled and what filled is closed`
}

function slippageSentence(draft: Draft) {
  if (draft.slippage.trim() === '') {
    return 'Slippage unset.'
  }
  return boundName(draft.slippage) === null ? `Slippage ${draft.slippage}% of the premium.` : `Slippage ${plain(draft.slippage)}.`
}

export function inPlainWords(draft: Draft): string[] {
  const names = draft.parameters.map((each) => each.name).filter((name) => name !== '')
  const session = sessionWords(draft)
  return [
    entrySentence(draft),
    ...bookSentences(draft),
    ...riskSentences(draft),
    ...lazySentences(draft.lazyLegs).map(sentence),
    exitSentence(draft),
    ...(session === null ? [] : [sentence(session)]),
    filterSentence(draft),
    sentence(choiceWords(draft)),
    slippageSentence(draft),
    ...(names.length === 0 ? [] : [`Sweeps may vary ${listed(names)}.`]),
  ]
}
