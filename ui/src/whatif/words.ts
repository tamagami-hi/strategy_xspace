import type { WhatIfNear, WhatIfOffer, WhatIfRefusedReason } from '../api/types/whatif'
import { ApiError } from '../api/client'
import { counted } from '../format/counts'
import { istTime } from '../format/time'
import { NO_PICTURE_WORDS } from './reasonWords'

const NO_RULE = 'No rule is installed, so nothing can be drawn.'
const NO_PAST =
  "The past's minutes are not all there, so there is nothing to draw from. The next market scan makes what is missing."
export const WAITING = 'Another picture is being drawn first. Yours comes next.'
export const NOT_TESTED =
  'Tried on the past days that were open while What if was built, not yet judged on the days kept unseen: only to be looked at, on the test stack.'
const NOT_TESTED_SHORT = 'Tried on open days, not yet on unseen ones'
const PATHS_FAILED = 'The paths have not passed their test'
const PRICES_FAILED = "The options' prices have not passed their test"
const SEE_BASIS = 'The tab Basis lists what has been tested.'
export const WHAT_IT_DOES =
  'From any minute of a past day, What if draws thousands of ways the rest of the day could have gone, made of real past days, and prices the options on each of them. It does not say which of them comes.'

export function testWords({ paths, prices }: Pick<WhatIfOffer['marks'], 'paths' | 'prices'>): readonly [short: string, whole: string] | null {
  if (paths === false || prices === false) {
    return [paths === false ? PATHS_FAILED : PRICES_FAILED, SEE_BASIS]
  }
  return paths === true ? null : [NOT_TESTED_SHORT, NOT_TESTED]
}

export function whyNothingIsOffered(offer: WhatIfOffer | undefined) {
  if (offer === undefined || offer.rule !== null) return null
  return offer.missing?.rule === 'no_past' ? NO_PAST : NO_RULE
}

type SaidByTheLines = 'line_out_of_reach' | 'day_after_the_start'

const REFUSED: Record<Exclude<WhatIfRefusedReason, SaidByTheLines>, string> = {
  ...NO_PICTURE_WORDS,
  before_the_rule: 'no rule made only from earlier days exists',
  locked: 'kept unseen until the tool has been tested on it',
  other_expiry: 'its options expire in a way the tool does not price',
  unread: 'its files could not be read',
  no_rule: 'no rule is installed, so nothing can be drawn',
  no_past: "the past's minutes are not all there, so there is nothing to draw from",
  no_smile: 'no option around the index traded at that minute',
  no_index: 'the index is unknown at that minute',
  too_early: 'it is too early in the day',
  too_late: 'too little of the day is left',
}
const NOT_OFFERED = 'What if does not offer it'
const WHAT_IF_REFUSED = 'what_if_refused'

const LINE_CODES: readonly SaidByTheLines[] = ['line_out_of_reach', 'day_after_the_start']

function isRefused(code: string): code is keyof typeof REFUSED {
  return code in REFUSED
}

export function isSaidByTheLines(code: string): code is SaidByTheLines {
  return LINE_CODES.some((each) => each === code)
}

export function refusedWords(reason: string) {
  return isRefused(reason) ? REFUSED[reason] : NOT_OFFERED
}

export function refusalOf(error: unknown): WhatIfRefusedReason | null {
  const code = error instanceof ApiError && error.code === WHAT_IF_REFUSED ? error.details.at(0)?.code : undefined
  return code !== undefined && (isRefused(code) || isSaidByTheLines(code)) ? code : null
}

export function notDrawnWords({ reason, ts }: { reason: WhatIfRefusedReason; ts: number }) {
  const at = istTime(ts)
  if (reason === 'no_smile') {
    return `No option around the index traded at ${at}, so nothing is drawn.`
  }
  return reason === 'no_index' ? `The index is unknown at ${at}, so nothing is drawn.` : `Nothing is drawn at ${at}: ${refusedWords(reason)}.`
}

export function olderRuleWords(made: number, drawn: number) {
  return `This link was made with rule ${made}. Rule ${drawn} is installed now, so the paths are other ones.`
}

export function leftOutWords(minutes: number) {
  return `${counted(minutes, 'minutes')} left out at this speed`
}

function ordinal(place: number) {
  const tens = place % 100
  const ending = tens > 10 && tens < 14 ? 'th' : (['th', 'st', 'nd', 'rd'][place % 10] ?? 'th')
  return `${place.toLocaleString('en-IN')}${ending}`
}

export function nearWords({ below }: WhatIfNear, paths: number) {
  const all = paths.toLocaleString('en-IN')
  if (below === 0) {
    return `below all ${all} paths`
  }
  return below >= paths ? `above all ${all} paths` : `near the ${ordinal(below)} path of ${all}`
}
