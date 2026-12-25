import type { Range } from '../../api/queries/strategies'
import type { RangeStart } from './rangeStart'
import type { YearsOffered } from './rangeYears'
import { rangeProblem } from './setup'

export const READING_DAYS = 'Reading the days held…'
const OWN_DATES = 'Your own dates: the test uses exactly these.'
const ARCHIVE = 'seconds data'

export interface Started {
  name: string
  held: string
  start: RangeStart | null
  offered: YearsOffered | null
  range: Range | null
  isOwn: boolean
}

function ownNote({ name, start, range }: Started) {
  if (range === null || rangeProblem(range) !== null) {
    return null
  }
  return start?.why === 'weekly' && range.from < start.date
    ? `Your own dates, from before ${start.date}, where ${name}'s weekly expiries begin: those days may have monthly expiries only. The test uses exactly these.`
    : OWN_DATES
}

function whyThere({ name, held }: Started, { date, why }: RangeStart) {
  return why === 'weekly'
    ? `Starts ${date}, where ${name}'s weekly expiries begin.`
    : `Starts ${date}, the first day of ${name}'s option chain in ${held}.`
}

export function startNote(started: Started): string | null {
  const { name, held, start, offered, range, isOwn } = started
  if (isOwn) {
    return ownNote(started)
  }
  const noChain = `${held} hold no option chain of ${name} to start from`
  if (range === null) {
    return offered === null ? null : `No start date: ${noChain}. Choose a year, All or your own dates.`
  }
  if (start !== null && range.from === start.date) {
    return whyThere(started, start)
  }
  if (offered === null || start !== null || range.from === offered.all.from) {
    return `Starts ${range.from}, the first day of ${offered === null ? ARCHIVE : held}.`
  }
  return `Starts ${range.from}, the first day of ${ARCHIVE}: ${noChain}, so choose a year or All for more.`
}
