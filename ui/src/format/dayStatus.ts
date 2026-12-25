import type { DayRow } from '../api/types'

const GAPS = ['no_data', 'axis_untrusted']

const STATUSES: Record<string, string> = {
  traded: 'traded',
  no_trade: 'no trade',
  filtered: 'filtered out',
  no_data: 'no data',
  axis_untrusted: 'strike axis untrusted',
  before_split: 'before its split or bonus',
}

export function isGap(day: Pick<DayRow, 'status'>) {
  return GAPS.includes(day.status)
}

interface RanDay {
  status: string
  first_entry_ts?: number | null
  data_source?: string | null
}

export function isLost(day: RanDay) {
  return day.status === 'no_data' && ((day.first_entry_ts ?? null) !== null || (day.data_source ?? null) !== null)
}

interface ShownDay extends RanDay {
  left_out?: { status: string; detail: string } | null
  last_trades?: number
}

export function dayStatusText(day: ShownDay) {
  if (isLost(day)) {
    return 'data lost'
  }
  const text = statusText(day.left_out?.status ?? day.status)
  return day.last_trades ? `${text}, an exit at the last price in the data` : text
}

export function statusText(status: string) {
  return STATUSES[status] ?? status.replaceAll('_', ' ')
}
