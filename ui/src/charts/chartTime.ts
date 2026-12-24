import type { UTCTimestamp } from 'lightweight-charts'

export const IST_SHIFT_S = 19_800
const MS_PER_SECOND = 1000

export function chartTime(ts: number) {
  return (Math.floor(ts / MS_PER_SECOND) + IST_SHIFT_S) as UTCTimestamp
}

export function tsAt(time: number) {
  return (time - IST_SHIFT_S) * MS_PER_SECOND
}
