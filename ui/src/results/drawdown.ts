import type { DayRow } from '../api/types'

const GAPS = ['no_data', 'axis_untrusted']

export function isGap(day: Pick<DayRow, 'status'>) {
  return GAPS.includes(day.status)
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

export function longestDrawdown(days: Pick<DayRow, 'date' | 'status' | 'net_pnl_paise'>[]) {
  let equity = 0
  let peak = 0
  let open: LongestDrawdown | null = null
  let longest: LongestDrawdown | null = null
  for (const day of days.filter((each) => !isGap(each))) {
    if (day.net_pnl_paise === null) {
      break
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
