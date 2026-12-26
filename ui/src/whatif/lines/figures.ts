import type { LineTable, PaiseAt } from '../../api/types/whatif'
import type { DaySeries } from '../../replay/charts/daySeries'
import { realDay } from '../charts/levels'

export type LineFigures = Omit<LineTable, 'line'>
export type Read = Pick<DaySeries, 'ts' | 'value'>

interface Point {
  ts: number
  paise: number
}

const HOUR_MS = 3_600_000
const PAISE_PER_RUPEE = 100
const PERCENT = 100
const NOWHERE: PaiseAt = { paise: null, ts: null }

function closesOf(series: Read, from: number, to: number) {
  const { minutes, levels } = realDay(series, from, { closes: to })
  const closes = levels.map((level) => (level === null ? null : Math.round(level * PAISE_PER_RUPEE)))
  const points = closes.flatMap((paise, at): Point[] => (paise === null ? [] : [{ ts: minutes[at], paise }]))
  return { start: closes.at(0) ?? null, close: closes.at(-1) ?? null, points }
}

function straddleFigures(series: Read, from: number, to: number): LineFigures['straddle'] {
  const { start, close, points } = closesOf(series, from, to)
  return { start_paise: start, close_paise: close, ...endsOf(points) }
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
  const { start, close, points } = closesOf(spot, from, to)
  return {
    start_paise: start,
    close_paise: close,
    change_percent: changeOf(start, close),
    ...endsOf(points),
    largest_within_an_hour_paise: largestWithinAnHour(points),
    straddle: straddle && straddleFigures(straddle, from, to),
  }
}
