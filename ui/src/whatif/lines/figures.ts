import type { LineTable, PaiseAt } from '../../api/types/whatif'
import { type DaySeries, reachedBy } from '../../replay/charts/daySeries'

export type LineFigures = Omit<LineTable, 'line'>
export type Read = Pick<DaySeries, 'ts' | 'value'>

interface Point {
  ts: number
  paise: number
}

const MINUTE_MS = 60_000
const HOUR_MS = 3_600_000
const PAISE_PER_RUPEE = 100
const PERCENT = 100
const NOWHERE: PaiseAt = { paise: null, ts: null }

function closeAt({ ts, value }: Read, minute: number) {
  const at = reachedBy(ts, minute) - 1
  const rupees = at >= 0 && ts[at] > minute - MINUTE_MS ? value[at] : null
  return rupees === null ? null : Math.round(rupees * PAISE_PER_RUPEE)
}

function minutesBetween(from: number, to: number) {
  return Array.from({ length: Math.floor((to - from) / MINUTE_MS) + 1 }, (_, at) => from + at * MINUTE_MS)
}

function closesOf(series: Read, from: number, to: number): Point[] {
  return minutesBetween(from, to).flatMap((ts) => {
    const paise = closeAt(series, ts)
    return paise === null ? [] : [{ ts, paise }]
  })
}

function furthest(points: readonly Point[], isFurther: (one: number, other: number) => boolean): PaiseAt {
  return points.reduce<Point | null>((held, each) => (held === null || isFurther(each.paise, held.paise) ? each : held), null) ?? NOWHERE
}

function endsOf(points: readonly Point[]) {
  return { lowest: furthest(points, (one, other) => one < other), highest: furthest(points, (one, other) => one > other) }
}

function largestWithinAnHour(points: readonly Point[]) {
  let largest: number | null = null
  points.forEach((from, at) => {
    for (let later = at + 1; later < points.length && points[later].ts - from.ts <= HOUR_MS; later += 1) {
      const move = points[later].paise - from.paise
      if (largest === null || Math.abs(move) > Math.abs(largest)) {
        largest = move
      }
    }
  })
  return largest
}

function changeOf(start: number | null, close: number | null) {
  return start === null || close === null ? null : Number((((close - start) / start) * PERCENT).toFixed(2))
}

export function lineFigures(spot: Read, straddle: Read | null, from: number, to: number): LineFigures {
  const points = closesOf(spot, from, to)
  const [start, close] = [closeAt(spot, from), closeAt(spot, to)]
  return {
    start_paise: start,
    close_paise: close,
    change_percent: changeOf(start, close),
    ...endsOf(points),
    largest_within_an_hour_paise: largestWithinAnHour(points),
    straddle: straddle && {
      start_paise: closeAt(straddle, from),
      close_paise: closeAt(straddle, to),
      ...endsOf(closesOf(straddle, from, to)),
    },
  }
}
