import type { DaySource, ReplayGrid } from '../api/types/replay'
import { type PickerDay, sourcesOf } from '../replay/pickerDays'

const DAY_MS = 86_400_000
const IST_OFFSET_MS = 19_800_000
const HOUR_MS = 3_600_000
const MINUTE_MS = 60_000
const SECOND_MS = 1000
const TYPED_TIME = /^(\d{2}):(\d{2})(?::(\d{2}))?$/

export function openable(days: readonly PickerDay[]) {
  return days.filter((day) => sourcesOf(day).length > 0)
}

export function neighbour(days: readonly PickerDay[], date: string, by: -1 | 1): PickerDay | null {
  const held = openable(days)
  const earlier = held.filter((day) => day.date < date)
  const later = held.filter((day) => day.date > date)
  return by < 0 ? (earlier.at(0) ?? null) : (later.at(-1) ?? null)
}

export function sourceOn(day: PickerDay, wanted: DaySource | undefined): DaySource {
  const sources = sourcesOf(day)
  return wanted !== undefined && sources.includes(wanted) ? wanted : sources[0]
}

function utcMidnight(date: string) {
  const [year, month, day] = date.split('-').map(Number)
  return Date.UTC(year, month - 1, day)
}

export function dayShift(from: string, to: string) {
  return utcMidnight(to) - utcMidnight(from)
}

export function within(grid: Pick<ReplayGrid, 'first_ts' | 'last_ts'>, ts: number) {
  return Math.min(Math.max(ts, grid.first_ts), grid.last_ts)
}

export function typedSecond(date: string, typed: string): number | null {
  const found = TYPED_TIME.exec(typed)
  if (found === null) {
    return null
  }
  const [, hours, minutes, seconds = '0'] = found
  return utcMidnight(date) - IST_OFFSET_MS + Number(hours) * HOUR_MS + Number(minutes) * MINUTE_MS + Number(seconds) * SECOND_MS
}

export function daysTo(date: string, expiry: string) {
  return Math.round(dayShift(date, expiry) / DAY_MS)
}
