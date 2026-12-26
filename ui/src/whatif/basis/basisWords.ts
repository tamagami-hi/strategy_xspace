import type { Missing, PictureAnswer, Trusted, VixGroup, VixGroupName, WhatIfOffer, WhatIfRule, WhatIfSetting } from '../../api/types/whatif'
import { countText, counted } from '../../format/counts'
import { vixText } from '../../format/numbers'
import { istTime } from '../../format/time'
import { UNKNOWN } from '../../format/unknown'
import { dayText } from '../lines/words'
import { whyMissing } from '../reasonWords'

type Row = readonly [name: string, ...cells: string[]]
export type Verdict = 'Passed' | 'Not passed' | 'Not tested yet'

export const RANGE = 'Of the values found when those days are drawn anew, 90 of 100 lie in the range.'

const GROUP_NAMES: Record<VixGroupName, string> = { calm: 'Calm', middle: 'Middle', nervous: 'Nervous' }
const BEGAN: Record<VixGroupName, string> = { calm: 'this calm', middle: 'like this one', nervous: 'this nervous' }
const NUMBER_NAMES: Readonly<Record<string, string>> = {
  follows_a_fall: 'How volatility answers a fall',
  follows_a_rise: 'How volatility answers a rise',
  with_the_clock: 'What passing time does to it',
  by_itself_an_hour: 'Its own drift',
}
const NOT_BUILT_NAMES: Readonly<Record<string, string>> = {
  spreads: 'The wider spreads of a fast market',
  expected: 'What the options price to the close',
  vix_groups: 'How the paths do on calm and on nervous days',
  turns: 'Days that turn',
  explained: "What is known of the day's events",
}

export function verdictOf(trusted: Trusted): Verdict {
  if (trusted === null) {
    return 'Not tested yet'
  }
  return trusted ? 'Passed' : 'Not passed'
}

function listed(all: readonly (string | number)[]) {
  return all.length < 2 ? all.join('') : `${all.slice(0, -1).join(', ')} and ${all.at(-1)}`
}

function inWords(name: string) {
  const words = name.replaceAll(/[_.]/g, ' ')
  return `${words.charAt(0).toUpperCase()}${words.slice(1)}`
}

export function eventsText({ events_entered: entered }: WhatIfOffer, { day }: WhatIfSetting) {
  const year = day.slice(0, 4)
  const isEntered: boolean | undefined = entered[year]
  if (isEntered === true) {
    return null
  }
  return isEntered === false
    ? `Nobody has entered the events of ${year}, so this day may be one.`
    : `Whether the events of ${year} are entered is not known, so this day may be one.`
}

export function alikeText({ minute_ts: minute, vix_x100: vix, past_days: { alike } }: WhatIfSetting) {
  const at = istTime(minute)
  const days = counted(alike, 'past days')
  return vix === null
    ? `India VIX is not known at ${at}. ${days} had as much time left.`
    : `At ${at} India VIX stood at ${vixText(vix)}. ${days} had as much time left and one near it.`
}

export function fewText({ past_days: { alike, by_run: runs, few } }: WhatIfSetting) {
  return few ? `Few days: this rests on ${counted(Math.min(alike, ...runs.map(({ days }) => days)), 'past days')}.` : null
}

export function runRows({ past_days: { by_run: runs } }: WhatIfSetting): Row[] {
  return runs.map(({ from_ts: from, to_ts: to, days }) => [`${istTime(from)} to ${istTime(to)}`, countText(days)])
}

export function ruleText({ version, made_on: madeOn, form_words: words }: WhatIfRule) {
  return `Rule ${version}, made on ${madeOn}: ${words}.`
}

export function yearsText({ years }: WhatIfRule) {
  return `It has numbers of its own for ${listed(years)}, ${years.length > 1 ? 'each ' : ''}made from earlier days alone.`
}

export function bendsText({ bends }: WhatIfRule) {
  return `How the smile usually bends as time passes is ${bends ? '' : 'not '}in it.`
}

export function restsText({ rests_on: { days } }: WhatIfSetting) {
  return days === null
    ? `On how many past days its numbers for this start rest is ${UNKNOWN}.`
    : `Its numbers for this start rest on ${counted(days, 'past days')}.`
}

export function numberRows({ rests_on: { numbers } }: WhatIfSetting): Row[] {
  const two = (value: number) => value.toFixed(2)
  return numbers.map(({ name, value, from, to }) => [
    NUMBER_NAMES[name] ?? inWords(name),
    two(value),
    from === null || to === null ? UNKNOWN : `${two(from)} to ${two(to)}`,
  ])
}

function timeName({ days_left: left, from, to }: WhatIfOffer['marks']['time_alone'][number]) {
  return `What time takes, ${left === 0 ? 'on the expiry day' : `${counted(left, 'days')} left`}, ${from} to ${to}`
}

export function testedRows({ marks }: WhatIfOffer): (readonly [string, Verdict])[] {
  const time: (readonly [string, Trusted])[] =
    marks.time_alone.length === 0 ? [['What time takes', null]] : marks.time_alone.map((each) => [timeName(each), each.trusted])
  const all: (readonly [string, Trusted])[] = [
    ['The paths, against past days', marks.paths],
    ["The rule's prices, against real ones", marks.prices],
    ['What options are worth after a turn', marks.after_a_turn],
    ['What brings a peak back after a fast move', marks.after_a_fast_move],
    ...time,
  ]
  return all.map(([name, trusted]) => [name, verdictOf(trusted)])
}

export function recordText({ watch }: WhatIfOffer) {
  const { since, days, closed_outside: outside, reason } = watch
  return reason === undefined
    ? `Since ${dayText(since)}: ${counted(days, 'days')}, the real price closed outside the edges on ${countText(outside)}.`
    : `Its own record since ${dayText(since)} is not known: ${whyMissing({ reason }, 'reason')}.`
}

function boundsText(below: number | null, before: number | null) {
  if (below === null) {
    return before === null ? UNKNOWN : `${vixText(before)} and above`
  }
  return before === null ? `below ${vixText(below)}` : `${vixText(before)} to ${vixText(below)}`
}

export function groupRows({ vix_groups: groups }: WhatIfOffer, { vix_group: own }: WhatIfSetting): (readonly [string, string, Verdict])[] {
  return groups.map(({ group, below_x100: below, trusted }, at) => [
    `${GROUP_NAMES[group]}${group === own?.group ? ', this start' : ''}`,
    boundsText(below, groups[at - 1]?.below_x100 ?? null),
    verdictOf(trusted),
  ])
}

export function noGroupsText({ missing = {} }: WhatIfOffer) {
  return `${NOT_BUILT_NAMES.vix_groups} is ${UNKNOWN}: ${whyMissing(missing, 'vix_groups')}.`
}

export function groupWarning(own: VixGroup | null) {
  return own?.trusted === false
    ? `Not to be trusted yet: on past days that began ${BEGAN[own.group]}, the real price left these edges more often than it should.`
    : null
}

export function haltsText({ halted: { paths, from_ts: from }, paths: all }: PictureAnswer) {
  const of = countText(all)
  if (paths === 0) {
    return `None of the ${of} paths reaches a trading halt.`
  }
  const isOne = paths === 1
  const first = from === null ? '' : `, ${isOne ? '' : 'the first '}at ${istTime(from)}`
  return `${countText(paths)} of ${of} paths ${isOne ? 'reaches' : 'reach'} a trading halt${first}. Nothing is drawn after it.`
}

export function spreadsText({ spreads }: WhatIfOffer) {
  return spreads === null
    ? null
    : `Fast-market spreads rest on ${counted(spreads.days.fast_fall, 'fast falls')} and ${counted(spreads.days.fast_rise, 'fast rises')}.`
}

export function notBuilt({ missing = {} }: WhatIfOffer, picture: PictureAnswer | null) {
  const all: Missing[] = [missing, picture?.missing ?? {}, ...(picture?.charts.map((chart) => chart.missing) ?? [])]
  const fields = all.flatMap((each) => Object.keys(each).filter((field) => each[field] === 'not_built_yet'))
  return [...new Set(fields)].map((field) => NOT_BUILT_NAMES[field] ?? inWords(field))
}
