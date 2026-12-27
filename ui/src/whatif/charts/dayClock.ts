import type { ReplayGrid } from '../../api/types/replay'
import { tsAt } from '../../charts/chartTime'
import { originOf } from '../../replay/charts/candles'
import { daySlots } from '../../replay/charts/dayFrame'

const SECOND_MS = 1000
const ROOM_AFTER_CLOSE = 0.02

export interface DayClock {
  origin: number
  width: number
  last: number
  closes: number
  slots: readonly number[]
}

export const NO_CLOCK: DayClock = { origin: 0, width: 1, last: 0, closes: 0, slots: [] }

function lead(width: number) {
  return width === 1 ? 0 : width * SECOND_MS
}

export function dayClock({ first_ts, last_ts }: Pick<ReplayGrid, 'first_ts' | 'last_ts'>, width: number): DayClock {
  const origin = originOf(first_ts)
  const day = daySlots(origin, last_ts, width)
  const last = day.at(-1) ?? origin
  const room = Array.from({ length: Math.ceil(day.length * ROOM_AFTER_CLOSE) }, (_, at) => last + (at + 1) * width * SECOND_MS)
  return { origin, width, last, closes: last_ts, slots: [...day, ...room] }
}

export function minuteOf(time: number, { width, last }: DayClock): number | null {
  const start = tsAt(time)
  return start > last ? null : start + lead(width)
}

export function placeIn(ts: number, { origin, width }: DayClock): number {
  return (ts - lead(width) - origin) / (width * SECOND_MS)
}

export function tsOf(place: number, { origin, width }: DayClock): number {
  return origin + place * width * SECOND_MS + lead(width)
}
