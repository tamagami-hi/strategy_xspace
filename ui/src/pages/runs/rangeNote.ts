import type { Range } from '../../api/queries/strategies'
import type { YearsOffered } from './rangeYears'
import { rangeProblem } from './setup'

export const READING_DAYS = 'Reading the days held…'
const OWN_DATES = 'Your own dates: the test uses exactly these.'
const ARCHIVE = 'seconds data'

export interface Started {
  name: string
  held: string
  weeklyStart: string | null
  offered: YearsOffered | null
  range: Range | null
  isOwn: boolean
}

function ownNote({ name, weeklyStart, range }: Started) {
  if (range === null || rangeProblem(range) !== null) {
    return null
  }
  return weeklyStart !== null && range.from < weeklyStart
    ? `Your own dates, from before ${weeklyStart}, where ${name}'s weekly expiries begin: those days may have monthly expiries only. The test uses exactly these.`
    : OWN_DATES
}

export function startNote(started: Started): string | null {
  const { name, held, weeklyStart, offered, range, isOwn } = started
  if (isOwn) {
    return ownNote(started)
  }
  if (range === null) {
    return offered === null ? null : `No start is set for ${name}: choose a year, All or your own dates.`
  }
  if (range.from === weeklyStart) {
    return `Starts ${range.from}, where ${name}'s weekly expiries begin.`
  }
  if (offered === null || weeklyStart !== null || range.from === offered.all.from) {
    return `Starts ${range.from}, the first day of ${offered === null ? ARCHIVE : held}.`
  }
  return `Starts ${range.from}, the first day of ${ARCHIVE}: no start is set for ${name} on ${held}, so choose a year or All for more.`
}
