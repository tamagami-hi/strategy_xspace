import type { PictureAnswer, Trusted, VixGroup, VixGroupName, WhatIfOffer, WhatIfSetting } from '../../api/types/whatif'
import { countText, counted } from '../../format/counts'
import { vixText } from '../../format/numbers'
import { istTime } from '../../format/time'
import { UNKNOWN } from '../../format/unknown'
import { eveningVixText, isEveningVix, whyEveningVix } from '../early'
import { haltText } from '../events/blockWords'
import { dayText } from '../lines/words'
import { whyMissing } from '../reasonWords'

const NOT_OPENED = 'not_opened_yet'
const NOT_JUDGED: readonly string[] = ['not_judged_yet', 'paths_not_judged_yet']
export type Verdict = 'Passed' | 'Not passed'

const GROUP_NAMES: Record<VixGroupName, string> = { calm: 'Calm', middle: 'Middle', nervous: 'Nervous' }
const BEGAN: Record<VixGroupName, string> = { calm: 'this calm', middle: 'like this one', nervous: 'this nervous' }
function verdictOf(trusted: boolean): Verdict {
  return trusted ? 'Passed' : 'Not passed'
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

export function alikeText({ minute_ts: minute, vix_x100: vix, past_days: { alike } }: WhatIfSetting, opens: number) {
  const at = istTime(minute)
  const days = counted(alike, 'past days')
  if (vix === null) {
    return `India VIX is not known at ${at}. ${days} had as much time left.`
  }
  const stood = isEveningVix(minute, opens) ? `${eveningVixText(vix)} ${whyEveningVix(opens)}` : `At ${at} India VIX stood at ${vixText(vix)}.`
  return `${stood} ${days} had as much time left and one near it. From them the paths take how the options' volatility moves by itself.`
}

export function differentText({ past_days: { by_run: runs } }: WhatIfSetting) {
  const drawn = runs.flatMap(({ days, different }) => (different === null ? [] : [{ days, different }]))
  const [least] = drawn.sort((one, other) => one.different - other.different)
  return least === undefined
    ? null
    : `The index on the paths is drawn from ${counted(least.days, 'past days')}, some more often than others, so together they say as much as ${countText(least.different)} drawn equally often.`
}

export function fewText({ past_days: { alike, by_run: runs, few } }: WhatIfSetting) {
  return few ? `Few days: this rests on ${counted(Math.min(alike, ...runs.map(({ days }) => days)), 'past days')}.` : null
}

export function eveningText({ recorded_evening: evening }: WhatIfSetting) {
  return evening === null ? null : `The close of ${dayText(evening)} is from our own recorder, because that day's download has not come yet.`
}

function timeName({ days_left: left, from, to }: WhatIfOffer['marks']['time_alone'][number]) {
  return `What time takes, ${left === 0 ? 'on the expiry day' : `${counted(left, 'days')} left`}, ${from} to ${to}`
}

export function testedRows({ marks }: WhatIfOffer): (readonly [string, Verdict])[] {
  const all: (readonly [string, Trusted])[] = [
    ['The paths, against past days', marks.paths],
    ["The rule's prices, against real ones", marks.prices],
    ['What options are worth after a turn', marks.after_a_turn],
    ['What brings a peak back after a fast move', marks.after_a_fast_move],
    ...marks.time_alone.map((each) => [timeName(each), each.trusted] as const),
  ]
  return all.flatMap(([name, trusted]) => (trusted === null ? [] : [[name, verdictOf(trusted)] as const]))
}

export function recordText({ watch }: WhatIfOffer) {
  const { since, days, closed_outside: outside, reason } = watch
  if (reason === NOT_OPENED) {
    return null
  }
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
  return groups.flatMap(({ group, below_x100: below, trusted }, at) => {
    const name = `${GROUP_NAMES[group]}${group === own?.group ? ', this start' : ''}`
    return trusted === null ? [] : [[name, boundsText(below, groups[at - 1]?.below_x100 ?? null), verdictOf(trusted)] as const]
  })
}

export function noGroupsText({ missing = {} }: WhatIfOffer) {
  if (NOT_JUDGED.includes(missing.vix_groups ?? '')) {
    return null
  }
  return `How the paths do on calm and on nervous days is ${UNKNOWN}: ${whyMissing(missing, 'vix_groups')}.`
}

export function groupWarning(own: VixGroup | null) {
  return own?.trusted === false
    ? `Not to be trusted yet: on past days that began ${BEGAN[own.group]}, the real price left these edges more often than it should.`
    : null
}

export function haltsText(picture: PictureAnswer) {
  return picture.halted.paths === 0
    ? `None of the ${countText(picture.paths)} paths reaches a trading halt.`
    : `${haltText(picture)} Nothing is drawn after it.`
}

export function spreadsText({ spreads }: WhatIfOffer) {
  return spreads === null
    ? null
    : `Fast-market spreads rest on ${counted(spreads.days.fast_fall, 'fast falls')} and ${counted(spreads.days.fast_rise, 'fast rises')}.`
}
