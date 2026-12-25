import type { IRange, SeriesMarker, Time, UTCTimestamp } from 'lightweight-charts'
import type { ChartTheme } from './chartTheme'
import { chartTime } from './chartTime'

export const MARKS_CAPTION = '▲ buy, ▼ sell; point at a mark for its fills'
export const TIP_LINES = 6
const MOST_TO_A_PLACE = 3
const MOST_RUN_TOGETHER = 2 / 3
const FEW = 2

export type Side = 'buy' | 'sell'

export interface Mark {
  ts: number
  text: string
  side: Side
}

export interface PlacedMark {
  time: UTCTimestamp
  side: Side
  text: string
}

function firstAtOrAfter(times: readonly number[], time: number) {
  let low = 0
  let high = times.length
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (times[middle] < time) {
      low = middle + 1
    } else {
      high = middle
    }
  }
  return low
}

function drawnTime(times: readonly number[], time: UTCTimestamp, holds: boolean): UTCTimestamp {
  const after = firstAtOrAfter(times, time)
  const at = holds && times[after] !== time ? after - 1 : after
  return at >= 0 && at < times.length ? (times[at] as UTCTimestamp) : time
}

export function placed(marks: readonly Mark[], times: readonly number[], holds: boolean): PlacedMark[] {
  return marks.map(({ ts, side, text }) => ({ time: drawnTime(times, chartTime(ts), holds), side, text }))
}

function markerOf({ time, side }: PlacedMark, theme: ChartTheme): SeriesMarker<Time> {
  const sold = side === 'sell'
  return {
    time,
    position: sold ? 'aboveBar' : 'belowBar',
    shape: sold ? 'arrowDown' : 'arrowUp',
    color: sold ? theme.loss : theme.gain,
  }
}

export function markersOf(marks: readonly PlacedMark[], theme: ChartTheme): SeriesMarker<Time>[] {
  const sides = new Map(marks.map((mark) => [`${mark.time} ${mark.side}`, mark] as const))
  return [...sides.values()].map((mark) => markerOf(mark, theme)).toSorted((left, right) => Number(left.time) - Number(right.time))
}

export interface Across {
  width: number
  room: number
  xOf: (time: Time) => number | null
}

function placesOf(xs: readonly number[], apart: number) {
  return xs.reduce<number[]>((places, x) => (x - (places.at(-1) ?? Number.NEGATIVE_INFINITY) < apart ? places : [...places, x]), [])
}

function isCrowd(side: readonly SeriesMarker<Time>[], { width, room, xOf }: Across) {
  if (side.length * room > width) {
    return true
  }
  const places = placesOf(
    side.map(({ time }) => xOf(time) ?? width),
    room / 2,
  )
  const runTogether = places.filter((x, at) => at > 0 && x - places[at - 1] < room).length
  const isPile = side.length > places.length * MOST_TO_A_PLACE + FEW
  const isBand = runTogether > places.length * MOST_RUN_TOGETHER + FEW
  return isPile || isBand
}

export function toldApart(arrows: readonly SeriesMarker<Time>[], { from, to }: IRange<Time>, across: Across) {
  const inView = arrows.filter(({ time }) => time >= from && time <= to)
  const above = inView.filter(({ position }) => position === 'aboveBar')
  const below = inView.filter(({ position }) => position !== 'aboveBar')
  return !isCrowd(above, across) && !isCrowd(below, across)
}

export function unseen(arrows: readonly SeriesMarker<Time>[]): SeriesMarker<Time>[] {
  const sides = new Map(arrows.map((arrow) => [arrow.position, arrow] as const))
  return arrows.filter((arrow) => sides.get(arrow.position) === arrow).map((arrow) => ({ ...arrow, size: 0 }))
}

export function fillsAt(marks: readonly PlacedMark[]): ReadonlyMap<number, readonly string[]> {
  return marks.reduce((found, { time, text }) => found.set(time, [...(found.get(time) ?? []), text]), new Map<number, string[]>())
}

export function tipLines(lines: readonly string[], most = TIP_LINES): string[] {
  const more = lines.length - most
  return more > 0 ? [...lines.slice(0, most), `and ${more} more`] : [...lines]
}
