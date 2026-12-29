import type { PictureAnswer, WhatIfSetting } from '../../api/types/whatif'
import type { EventStretch, Explained } from '../../api/types/whatifEvents'
import { countText, counted } from '../../format/counts'
import { vixText } from '../../format/numbers'
import { istTime } from '../../format/time'
import { UNKNOWN } from '../../format/unknown'
import { eveningVixText, isEveningVix } from '../early'
import { MINUTE_MS, daysOf, earlierDays, haltCount, hasCome, oneOf, percentText, shownStretches, sortOf, timesText } from './kinds'

const HOUR_MS = 60 * MINUTE_MS
const TOO_FEW = 'Too few for a middle one: the days stand below.'
export const NOT_ENTERED = 'When it comes is not entered, so nothing is counted from its minute.'

export const HOW_BESIDE = 'The times hold a day beside the middle path, each by its own India VIX and by what is usual at that hour.'

export interface Facts {
  picture: PictureAnswer
  setting: WhatIfSetting
  underlying: string
  opens: number
}

function whenText({ at_ts: at }: Explained, before = 'at ') {
  return at === null ? 'today' : `${before}${istTime(at)}`
}

function isOver({ at_ts: at }: Explained, { minute_ts: minute }: PictureAnswer) {
  return at !== null && minute >= at + HOUR_MS
}

function announcedText(each: Explained, picture: PictureAnswer) {
  if (each.at_ts !== null && isOver(each, picture)) {
    return `It came at ${istTime(each.at_ts)}; its hour is over.`
  }
  const isPast = hasCome(each, picture)
  if (each.kind === 'budget') {
    return `The Budget speech ${isPast ? 'began' : 'begins'} ${whenText(each)}.`
  }
  return `The RBI ${isPast ? 'announced' : 'announces'} its decision ${whenText(each)}.`
}

function gapText({ gap }: Explained, underlying: string) {
  if (gap === null) {
    return `How far ${underlying} opened from the evening before is ${UNKNOWN}.`
  }
  const { percent, times_usual: times } = gap
  return `${underlying} opened ${percentText(percent)} ${percent < 0 ? 'below' : 'above'} the evening before, ${timesText(times)} a usual night.`
}

function fewText({ earlier: { days } }: Explained, { picture, setting: { vix_x100: vix, minute_ts: read }, opens }: Facts) {
  const at = istTime(read)
  const only = `Only ${counted(days, 'past days')} with as much time left had one near it.`
  if (vix === null) {
    return `India VIX is not known at ${at}. ${only}`
  }
  if (isEveningVix(read, opens)) {
    return `${eveningVixText(vix)} ${only}`
  }
  return `${read === picture.minute_ts ? 'India VIX stands' : `At ${at} India VIX stood`} at ${vixText(vix)}. ${only}`
}

export function haltText(picture: PictureAnswer) {
  const { paths, from_ts: from } = picture.halted
  return `${haltCount(picture)}${from === null ? '' : `, ${paths === 1 ? '' : 'the first '}at ${istTime(from)}`}.`
}

export function whatText(each: Explained, facts: Facts) {
  switch (each.kind) {
    case 'budget':
    case 'policy':
      return announcedText(each, facts.picture)
    case 'election':
      return `The votes of a general election are counted today${each.at_ts === null ? '' : `, from ${istTime(each.at_ts)}, before the market opens`}.`
    case 'large_gap':
      return gapText(each, facts.underlying)
    case 'monthly_expiry':
      return `Monthly expiry: the settlement is made in the last half hour${each.at_ts === null ? '' : `, from ${istTime(each.at_ts)}`}.`
    case 'last_hour_of_expiry':
      return `The last hour of a ${sortOf(each)}expiry day.`
    case 'last_half_hour_of_expiry':
      return `The last half hour of a ${sortOf(each)}expiry day.`
    case 'few_days':
      return fewText(each, facts)
    default:
      return haltText(facts.picture)
  }
}

export function earlierText(each: Explained) {
  const { days, not_read: unread, without_a_minute: without } = each.earlier
  if (each.kind === 'few_days') {
    return null
  }
  const areNot = `${unread === 1 ? 'is' : 'are'} entered and not read here, kept unseen or not held.`
  if (days === 0) {
    return `No earlier day of this kind is held, so there is no figure.${unread > 0 ? ` ${countText(unread)} ${areNot}` : ''}`
  }
  const held = `${earlierDays(each, days)} ${days === 1 ? 'is' : 'are'} held`
  const isIn = `the minute is not entered, so ${without === 1 ? 'it is' : 'they are'} in no figure.`
  return `${held}${unread > 0 ? `; ${countText(unread)} more ${areNot}` : '.'}${without > 0 ? ` On ${countText(without)} of them ${isIn}` : ''}`
}

function spanText({ by, from_ts: from, to_ts: to }: EventStretch, { at_ts: at }: Explained, { minute_ts: minute }: PictureAnswer) {
  if (by === 'close') {
    return from > minute ? `From ${istTime(from)} to the close` : 'By the close'
  }
  return `Within ${at !== null && from > at ? 'the next ' : ''}${counted(Math.round((to - from) / MINUTE_MS), 'minutes')}`
}

function wentText(span: string, { days, further, middle_times: middle, furthest_times: furthest }: EventStretch & { middle_times: number }) {
  const far = furthest === null ? '' : `; at the furthest ${timesText(furthest)}`
  return `${span} the index went ${timesText(middle)} as far as on the middle path, the middle one of ${counted(days, 'days')}${far}. On ${countText(further)} of the ${countText(days)} it went further than the middle path; about half would be right.`
}

export function stretchTexts(each: Explained, picture: PictureAnswer) {
  const stretches = shownStretches(each)
  if (each.earlier.days === 0) {
    return []
  }
  if (stretches.length > 0 && stretches.every(({ days, middle_times: middle }) => days > 0 && middle === null)) {
    return [TOO_FEW]
  }
  return stretches.map((stretch) => {
    const { days, middle_times: middle } = stretch
    const span = spanText(stretch, each, picture)
    if (middle !== null) {
      return wentText(span, { ...stretch, middle_times: middle })
    }
    return days === 0 ? `${span}: on none of the earlier days can it be counted.` : `${span}: too few for a middle one, the days stand below.`
  })
}

function drawnFrom(each: Explained) {
  if (each.drawn_from === null) {
    return ''
  }
  const { days, such } = each.drawn_from
  const were = such > 1 ? `${countText(such)} were ${daysOf(each, such)}` : `${such === 0 ? 'none' : '1'} was ${oneOf(each.kind)}`
  return ` Of the ${counted(days, 'past days')} they are drawn from ${were}.`
}

export function unknowingText(each: Explained) {
  switch (each.kind) {
    case 'budget':
      return `The paths do not know that a Budget is read.${drawnFrom(each)} Their volatility follows the index as on any day.`
    case 'policy':
      return `The paths do not know that anything is announced ${whenText(each)}${each.at_ts === null ? '.' : ': that minute is like any other to them.'}${drawnFrom(each)}`
    case 'election':
      return `The paths do not know that votes are counted.${drawnFrom(each)}`
    case 'large_gap':
      return `The paths begin after the gap and do not know of it${each.at_ts === null ? '' : `: a day's movement is counted from ${istTime(each.at_ts + MINUTE_MS)}`}.`
    case 'monthly_expiry':
      return 'Up to 15:00 the paths make no difference between a monthly and a weekly expiry. The last half hour they draw by how far it went on earlier monthly expiry days.'
    case 'few_days':
      return 'The paths are drawn from these days, so each of them weighs much, and how far they went says nothing more.'
    case 'halt':
      return 'What the market does after a halt is not drawn.'
    default:
      return "The prices of this hour were judged by no mark. The figures here are the index's alone."
  }
}

export function shownText({ kind, days, earlier }: Explained) {
  if (days.length >= earlier.days) {
    return null
  }
  const some = `${countText(days.length)} of the ${countText(earlier.days)} days`
  return kind === 'few_days' ? `${some}, the nearest in India VIX first.` : `${some}: the newest, and the one that went furthest.`
}
