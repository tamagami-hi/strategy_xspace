import type { Range } from '../../api/queries/strategies'
import type { RangeStart } from './rangeStart'
import { rangeProblem } from './setup'

export interface YearsOffered {
  all: Range
  years: readonly string[]
}

export interface OwnRange {
  from: string | null
  to: string | null
}

export type YearState = 'chosen' | 'part' | 'none'

const YEAR_LENGTH = 4

function yearOf(date: string) {
  return date.slice(0, YEAR_LENGTH)
}

function earlier(one: string, other: string) {
  return one < other ? one : other
}

function later(one: string, other: string) {
  return one > other ? one : other
}

export function spanDates(range: Range | null): string[] {
  if (range === null || rangeProblem(range) !== null) {
    return []
  }
  const first = Number(yearOf(range.from))
  const after = Array.from({ length: Number(yearOf(range.to)) - first }, (_, index) => `${first + index + 1}-01-01`)
  return [range.from, ...after, range.to]
}

export function yearsOffered(dates: readonly string[], startsAt: string | null): YearsOffered | null {
  const sorted = dates.toSorted()
  const last = sorted.at(-1)
  if (last === undefined) {
    return null
  }
  const from = later(startsAt ?? '', sorted[0])
  if (from > last) {
    return null
  }
  return { all: { from, to: last }, years: [...new Set(sorted.filter((date) => date >= from).map(yearOf))] }
}

export function yearRange({ all }: YearsOffered, year: string): Range {
  return { from: later(`${year}-01-01`, all.from), to: earlier(`${year}-12-31`, all.to) }
}

export function yearState(range: Range | null, offered: YearsOffered, year: string): YearState {
  if (range === null || rangeProblem(range) !== null) {
    return 'none'
  }
  const own = yearRange(offered, year)
  if (range.from <= own.from && range.to >= own.to) {
    return 'chosen'
  }
  return range.from <= `${year}-12-31` && range.to >= `${year}-01-01` ? 'part' : 'none'
}

export function yearPicked(range: Range | null, offered: YearsOffered, year: string): Range {
  const own = yearRange(offered, year)
  const chosen = offered.years.filter((each) => yearState(range, offered, each) === 'chosen')
  if (range === null || chosen.length === 0 || chosen.includes(year)) {
    return own
  }
  return { from: earlier(range.from, own.from), to: later(range.to, own.to) }
}

export function isOpen(own: OwnRange | null) {
  return own === null || own.from === null || own.to === null
}

export function rangeOver(own: OwnRange | null, byDefault: Range | null): Range | null {
  return own === null ? byDefault : { from: own.from ?? byDefault?.from ?? '', to: own.to ?? byDefault?.to ?? '' }
}

export function isSameRange(one: Range | null, other: Range | null) {
  return one !== null && other !== null && one.from === other.from && one.to === other.to
}

export function defaultRange(offered: YearsOffered | null, start: RangeStart | null, archive: Range | null): Range | null {
  return start === null || offered === null ? archive : { from: later(start.date, offered.all.from), to: offered.all.to }
}
