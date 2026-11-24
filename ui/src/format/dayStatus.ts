import type { DayRow } from '../api/types'

const GAPS = ['no_data', 'axis_untrusted']

const STATUSES: Record<string, string> = {
  traded: 'traded',
  no_trade: 'no trade',
  filtered: 'filtered out',
  no_data: 'no data',
  axis_untrusted: 'strike axis untrusted',
}

export function isGap(day: Pick<DayRow, 'status'>) {
  return GAPS.includes(day.status)
}

export function isLost(day: { status: string; first_entry_ts?: number | null }) {
  return day.status === 'no_data' && (day.first_entry_ts ?? null) !== null
}

export function dayStatusText(day: { status: string; first_entry_ts?: number | null }) {
  return isLost(day) ? 'data lost' : statusText(day.status)
}

export function statusText(status: string) {
  return STATUSES[status] ?? status.replaceAll('_', ' ')
}
