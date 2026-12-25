import type { Range } from '../../api/queries/strategies'
import type { SetupSpec } from '../../api/types/runs'
import type { RangeStart } from './rangeStart'
import type { YearsOffered } from './rangeYears'
import { rangeProblem, tradedBy } from './setup'

export const READING_DAYS = 'Reading the days held…'
const OWN_DATES = 'Your own dates: the test uses exactly these.'
const ARCHIVE = 'seconds data'

export function needsOf(spec: SetupSpec) {
  return tradedBy(spec).every((each) => each === 'equity') ? 'charges' : 'a lot size and charges'
}

export interface Started {
  name: string
  held: string
  start: RangeStart | null
  chainFrom: string | null
  needs: string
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

function whyThere({ name, held, chainFrom, needs }: Started, { date, why }: RangeStart) {
  if (why === 'weekly') {
    return `Starts ${date}, where ${name}'s weekly expiries begin.`
  }
  return why === 'chain'
    ? `Starts ${date}, the first day of ${name}'s option chain in ${held}.`
    : `Starts ${date}, the first day with ${needs} for ${name}. Its option chain is held from ${chainFrom}; a test from an earlier day uses the nearest ones entered and names them, or is refused and says why.`
}

function noStart({ name, held, chainFrom, needs, range }: Started) {
  const starts = range === null ? 'No start date' : `Starts ${range.from}, the first day of ${ARCHIVE}`
  if (chainFrom !== null) {
    return `${starts}: no day of ${name}'s option chain in ${held} has ${needs} of its own. A test there uses the nearest ones entered and names them, or is refused and says why.`
  }
  const noChain = `${held} hold no option chain of ${name} to start from`
  return `${starts}: ${noChain}${range === null ? '. Choose a year, All or your own dates.' : ', so choose a year or All for more.'}`
}

export function startNote(started: Started): string | null {
  const { held, start, chainFrom, offered, range, isOwn } = started
  if (isOwn) {
    return ownNote(started)
  }
  if (range === null) {
    return offered === null ? null : noStart(started)
  }
  if (start !== null && range.from === start.date) {
    return whyThere(started, start)
  }
  if (offered === null || start !== null || (chainFrom === null && range.from === offered.all.from)) {
    return `Starts ${range.from}, the first day of ${offered === null ? ARCHIVE : held}.`
  }
  return noStart(started)
}
