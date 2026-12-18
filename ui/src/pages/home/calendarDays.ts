import { hasOptionChain, minutesOnly, underlyingLabel } from '../../api/catalogue'
import type { Catalogue } from '../../api/types'
import type { MarketDay, MarketDays } from '../../api/types/market'
import { EXPIRY_WORDS, isExpiryDay } from '../../components/ExpiryMark'

export type DayState = 'data' | 'untrusted' | 'none' | 'weekend' | 'outside'

export interface CalendarDay {
  date: string
  state: DayState
  seconds: boolean
  minutes: boolean
  stored: boolean
  expiry: boolean
}

export interface ArchiveDays {
  first: string
  newest: string
  held: ReadonlyMap<string, MarketDay>
  minutes: ReadonlySet<string>
  expiries: ReadonlySet<string>
}

export const UNTRUSTED_GLYPH = '!'
export const SECONDS_GLYPH = 's'
export const MINUTES_GLYPH = 'm'
const FIRST_UNDERLYING = 'NIFTY'
const SUNDAY = 0
const SATURDAY = 6

const STATE_WORDS: Record<DayState, string> = {
  data: 'data',
  untrusted: 'axis untrusted',
  none: 'no file (a holiday or not saved)',
  weekend: 'weekend',
  outside: 'outside the archive',
}

export interface ChainName {
  name: string
  label: string
  minutesOnly: boolean
}

export function chainNames(catalogue: Catalogue | undefined): ChainName[] {
  const names = (catalogue?.underlyings ?? [])
    .filter((entry) => hasOptionChain(entry) || (entry.kind === 'index' && minutesOnly(entry)))
    .map((entry) => ({ name: entry.name, label: underlyingLabel(entry), minutesOnly: minutesOnly(entry) }))
  const first = ({ name }: ChainName) => name === FIRST_UNDERLYING
  return [...names.filter(first), ...names.filter((each) => !first(each))]
}

function minutesOf(read: MarketDays): string[] {
  const held = read.days.filter((day) => day.minutes === true).map((day) => day.date)
  return [...held, ...(read.minute_days ?? [])]
}

export function unreadableNote(read: MarketDays | undefined): string | null {
  const unreadable = read?.minutes_unreadable ?? []
  return unreadable.length === 0 ? null : `These candle folders could not be read, so their days are missing: ${unreadable.join(', ')}.`
}

function expiryDays(read: MarketDays): string[] {
  const named = Object.entries(read.minute_expiries ?? {})
  const seconds = read.days.filter((day) => isExpiryDay(day.date, day.expiry)).map((day) => day.date)
  return [...seconds, ...named.filter(([date, expiry]) => isExpiryDay(date, expiry)).map(([date]) => date)]
}

export function archiveOf(read: MarketDays): ArchiveDays | null {
  const days = read.days
  const minutes = minutesOf(read)
  const dates = [...days.map((day) => day.date), ...minutes].toSorted()
  if (dates.length === 0) {
    return null
  }
  return {
    first: dates[0],
    newest: dates[dates.length - 1],
    held: new Map(days.map((day) => [day.date, day])),
    minutes: new Set(minutes),
    expiries: new Set(expiryDays(read)),
  }
}

function isWeekend(date: string) {
  const weekday = new Date(`${date}T00:00:00Z`).getUTCDay()
  return weekday === SUNDAY || weekday === SATURDAY
}

function stateOf(archive: ArchiveDays, date: string): DayState {
  const held = archive.held.get(date)
  if (held) {
    return held.axis_trusted ? 'data' : 'untrusted'
  }
  if (archive.minutes.has(date)) {
    return 'data'
  }
  if (date < archive.first || date > archive.newest) {
    return 'outside'
  }
  return isWeekend(date) ? 'weekend' : 'none'
}

export function dayOf(archive: ArchiveDays, date: string): CalendarDay {
  const state = stateOf(archive, date)
  return {
    date,
    state,
    seconds: archive.held.has(date),
    minutes: archive.minutes.has(date),
    stored: archive.held.get(date)?.in_store ?? false,
    expiry: archive.expiries.has(date),
  }
}

function heldWords({ seconds, minutes }: CalendarDay): string[] {
  const held = [...(seconds ? ['seconds'] : []), ...(minutes ? ['minutes'] : [])]
  return held.length === 0 ? [] : [held.join(' and ')]
}

export function opens(day: CalendarDay): boolean {
  return day.state === 'data' || day.minutes
}

export function dayText(day: CalendarDay): string {
  const { date, state, stored, expiry } = day
  const words = [STATE_WORDS[state], ...heldWords(day), ...(stored ? ['in the replay store'] : []), ...(expiry ? [EXPIRY_WORDS] : [])]
  return `${date}: ${words.join(', ')}`
}
