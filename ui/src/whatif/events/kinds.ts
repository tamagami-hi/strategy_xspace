import type { PictureAnswer } from '../../api/types/whatif'
import type { EventKind, EventStretch, Explained } from '../../api/types/whatifEvents'
import { countText, unitOf } from '../../format/counts'

export const MINUTE_MS = 60_000

interface KindNames {
  title: string
  days: string
  one: string
}

const EXPIRY = { days: 'expiry days', one: 'an expiry day' }
const NAMES: Record<EventKind, KindNames> = {
  budget: { title: 'Budget day', days: 'Budget days', one: 'a Budget day' },
  policy: { title: 'RBI day', days: 'RBI days', one: 'an RBI day' },
  election: { title: 'Election day', days: 'election days', one: 'an election day' },
  large_gap: { title: 'Large gap', days: 'days with such a gap', one: 'a day with such a gap' },
  monthly_expiry: { title: 'Monthly expiry', ...EXPIRY },
  last_hour_of_expiry: { title: 'The last hour of an expiry day', ...EXPIRY },
  last_half_hour_of_expiry: { title: 'The last half hour of an expiry day', ...EXPIRY },
  few_days: { title: 'Few days', days: 'days', one: 'a day' },
  halt: { title: 'Trading halts', days: 'days on which the index stood as far from the evening before', one: 'such a day' },
}
const KINDS = Object.keys(NAMES) as EventKind[]

export function inOrder(explained: readonly Explained[]) {
  return KINDS.flatMap((kind) => explained.filter((each) => each.kind === kind))
}

export function titleOf(kind: EventKind) {
  return NAMES[kind].title
}

export function oneOf(kind: EventKind) {
  return NAMES[kind].one
}

export function sortOf({ is_monthly: isMonthly }: Explained) {
  if (isMonthly === null) {
    return ''
  }
  return isMonthly ? 'monthly ' : 'weekly '
}

export function daysOf(each: Explained, count: number) {
  return `${sortOf(each)}${unitOf(count, NAMES[each.kind].days)}`
}

export function earlierDays(each: Explained, count: number) {
  return `${countText(count)} earlier ${daysOf(each, count)}`
}

export function isAnnounced({ kind }: Explained) {
  return kind === 'budget' || kind === 'policy'
}

export function hasCome({ at_ts: at }: Explained, { minute_ts: minute }: PictureAnswer) {
  return at !== null && minute >= at
}

export function shownStretches({ kind, stretches }: Explained): readonly EventStretch[] {
  return kind === 'policy' ? stretches.filter(({ by }) => by !== 'close') : stretches
}

export function haltCount({ halted: { paths }, paths: all }: PictureAnswer) {
  return `${countText(paths)} of ${countText(all)} paths ${paths === 1 ? 'reaches' : 'reach'} a trading halt`
}

export function timesText(times: number) {
  return `${times.toFixed(1)} times`
}

const percent = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 2 })

export function percentText(value: number) {
  return `${percent.format(Math.abs(value))}%`
}
