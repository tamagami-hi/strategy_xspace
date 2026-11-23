import type { DayRow } from '../api/types'
import { isGap } from '../format/dayStatus'
import { UNKNOWN } from '../format/unknown'

export function sessionsOf<D extends Pick<DayRow, 'status'>>(days: D[]): D[] {
  return days.filter((day) => !isGap(day))
}

export interface LongestDrawdown {
  days: number
  start: string
  end: string
  recovered: boolean
}

function longer(left: LongestDrawdown | null, right: LongestDrawdown | null) {
  return left !== null && (right === null || left.days >= right.days) ? left : right
}

function extended(open: LongestDrawdown | null, date: string): LongestDrawdown {
  return open === null
    ? { days: 1, start: date, end: date, recovered: false }
    : { ...open, days: open.days + 1, end: date }
}

export type Longest = LongestDrawdown | null | typeof UNKNOWN

export function longestDrawdown(days: Pick<DayRow, 'date' | 'status' | 'net_pnl_paise'>[]): Longest {
  let equity = 0
  let peak = 0
  let open: LongestDrawdown | null = null
  let longest: LongestDrawdown | null = null
  for (const day of sessionsOf(days)) {
    if (day.net_pnl_paise === null) {
      return UNKNOWN
    }
    equity += day.net_pnl_paise
    if (equity < peak) {
      open = extended(open, day.date)
      continue
    }
    peak = equity
    longest = longer(longest, open && { ...open, recovered: true })
    open = null
  }
  return longer(longest, open)
}
