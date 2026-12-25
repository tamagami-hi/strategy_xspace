import type { Metric } from '../../api/types'
import { counted } from '../../format/counts'
import { atDate, dayName, monthName, shortDayName } from './words'

const DAY_MS = 86_400_000
const WEEK_DAYS = 7
const FOURTH = 4
const SHORT_MONTH = 3
const WEEK_KEY = /^(\d{4})-W(\d{2})$/
const FEWEST_STEPS = 3
const NICE = [1, 2, 5, 10]
const PAISE_PER_RUPEE = 100

export interface Period {
  key: string
  name: string
  title: string
  from: string
  to: string
  paise: number | null
}

function isoDate(at: number) {
  return new Date(at).toISOString().slice(0, 10)
}

function entriesOf(metric: Metric | undefined): [string, number | null][] {
  const value: unknown = metric?.value
  return typeof value === 'object' && value !== null
    ? Object.entries(value as Record<string, number | null>).toSorted(([left], [right]) => left.localeCompare(right))
    : []
}

function mondayOf(year: number, week: number) {
  const fourth = Date.UTC(year, 0, FOURTH)
  const weekday = (new Date(fourth).getUTCDay() + WEEK_DAYS - 1) % WEEK_DAYS
  return fourth + ((week - 1) * WEEK_DAYS - weekday) * DAY_MS
}

function inYears(entries: [string, number | null][]) {
  return new Set(entries.map(([key]) => key.slice(0, 4))).size > 1
}

function named(name: string, year: string, withYear: boolean) {
  return withYear ? `${name} ${year.slice(2)}` : name
}

export function weeksOf(metric: Metric | undefined): Period[] {
  const entries = entriesOf(metric)
  const withYear = inYears(entries)
  return entries.flatMap(([key, paise]) => {
    const [, year, week] = WEEK_KEY.exec(key) ?? []
    if (year === undefined) {
      return []
    }
    const from = isoDate(mondayOf(Number(year), Number(week)))
    const to = isoDate(atDate(from) + (WEEK_DAYS - 1) * DAY_MS)
    const name = named(shortDayName(from), from.slice(0, 4), withYear)
    return [{ key, name, title: `Week of ${dayName(from, true)}`, from, to, paise }]
  })
}

export function monthsOf(metric: Metric | undefined): Period[] {
  const entries = entriesOf(metric)
  const withYear = inYears(entries)
  return entries.map(([key, paise]) => {
    const [year, month] = key.split('-').map(Number)
    const first = Date.UTC(year, month - 1, 1)
    const name = monthName(first)
    const short = name.slice(0, SHORT_MONTH)
    return {
      key,
      name: named(short, key.slice(0, 4), withYear),
      title: `${name} ${year}`,
      from: isoDate(first),
      to: isoDate(Date.UTC(year, month, 0)),
      paise,
    }
  })
}

export function wonLine(periods: Period[], units: string) {
  const known = periods.filter(({ paise }) => paise !== null)
  const won = known.filter(({ paise }) => (paise ?? 0) > 0).length
  const lacking = periods.length - known.length
  const rest = lacking === 0 ? '' : `, ${counted(lacking, units)} ${lacking === 1 ? 'is' : 'are'} unknown`
  return `${won} of ${counted(known.length, units)} made money${rest}`
}

function stepOf(span: number) {
  const rough = span / FEWEST_STEPS
  const power = 10 ** Math.floor(Math.log10(rough))
  return power * (NICE.find((nice) => nice * power >= rough) ?? 10)
}

export function barsScale(values: number[]) {
  const top = Math.max(0, ...values)
  const bottom = Math.min(0, ...values)
  const step = Math.max(stepOf(top - bottom || PAISE_PER_RUPEE), PAISE_PER_RUPEE)
  const low = Math.floor(bottom / step) * step || 0
  const high = Math.max(Math.ceil(top / step), low === 0 ? 1 : 0) * step
  const count = Math.round((high - low) / step)
  return { low, high, ticks: Array.from({ length: count + 1 }, (_, at) => low + at * step) }
}
