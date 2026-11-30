import { hasOptionChain } from '../../api/catalogue'
import type { Catalogue } from '../../api/types'
import type { MarketDay } from '../../api/types/market'

export type DayState = 'data' | 'untrusted' | 'none' | 'weekend' | 'outside'

export interface CalendarDay {
  date: string
  state: DayState
  stored: boolean
  expiry: boolean
}

export interface ArchiveDays {
  first: string
  newest: string
  held: ReadonlyMap<string, MarketDay>
  expiries: ReadonlySet<string>
}

export const UNTRUSTED_GLYPH = '!'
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

export function chainNames(catalogue: Catalogue | undefined): string[] {
  const names = (catalogue?.underlyings ?? [])
    .filter(hasOptionChain)
    .map(({ name }) => name)
  return [...names.filter((name) => name === FIRST_UNDERLYING), ...names.filter((name) => name !== FIRST_UNDERLYING)]
}

export function archiveOf(days: readonly MarketDay[]): ArchiveDays | null {
  const dates = days.map((day) => day.date).toSorted()
  if (dates.length === 0) {
    return null
  }
  return {
    first: dates[0],
    newest: dates[dates.length - 1],
    held: new Map(days.map((day) => [day.date, day])),
    expiries: new Set(days.flatMap((day) => (day.expiry === null ? [] : [day.expiry]))),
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
    stored: archive.held.get(date)?.in_store ?? false,
    expiry: state !== 'outside' && archive.expiries.has(date),
  }
}

export function dayText({ date, state, stored, expiry }: CalendarDay): string {
  const words = [STATE_WORDS[state], ...(stored ? ['in the replay store'] : []), ...(expiry ? ['expiry'] : [])]
  return `${date}: ${words.join(', ')}`
}
