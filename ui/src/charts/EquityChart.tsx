import { useMemo } from 'react'
import type { DayRow, EquityCurve, EquityPoint, FillRow } from '../api/types'
import { counted } from '../format/counts'
import { istSeconds } from '../format/time'
import { type IndicatorKey, type IndicatorLine, createIndicatorBook } from '../replay/charts/indicatorLines'
import type { Stream } from '../replay/charts/indicatorRun'
import { curveStop, drawnPart, lastDrawn } from './curve'
import { type CurveUnit, RUPEES } from './curveUnit'
import type { Mark } from './fillMarks'
import { type Band, type LinePoint, PriceChart } from './PriceChart'

const NO_MARKS: Mark[] = []
const NONE: readonly IndicatorKey[] = []
const DRAW_ALL = 'Draw all the points, then zoom in, to see each fill at its own time'
const LEFT_OUT = ', left out of every figure'

function dayStart(date: string) {
  return Date.parse(`${date}T00:00:00+05:30`)
}

function pointOf({ ts, date, equity_paise: value }: EquityPoint): LinePoint {
  return { ts: ts ?? dayStart(date), value }
}

function inUnit(points: readonly LinePoint[], unit: CurveUnit): LinePoint[] {
  return points.map(({ ts, value }) => ({ ts, value: value === null ? null : unit.of(value) }))
}

function ordersText({ brokerage_orders: orders, freeze_qty: freeze }: FillRow) {
  if (orders === undefined) {
    return ''
  }
  if (freeze === null || freeze === undefined) {
    return ', freeze quantity unknown'
  }
  return orders > 1 ? `, brokerage on ${orders} orders of at most ${freeze}` : ''
}

function fillLine(fill: FillRow, daily: boolean) {
  const { ts, date, side, quantity, leg, reason } = fill
  const when = daily ? date : `${date} ${istSeconds(ts)}`
  const later = fill.counted_on === undefined ? '' : `, counted on ${fill.counted_on}`
  return `${when} ${side} ${quantity}, leg ${leg + 1}, ${reason}${ordersText(fill)}${later}${fill.left_out ? LEFT_OUT : ''}`
}

type Curve = Pick<EquityCurve, 'resolution' | 'points'>
type Days = readonly Pick<DayRow, 'date' | 'kept'>[] | undefined
type Unmarked = 'day' | 'stop'

function markOf(fill: FillRow, daily: boolean): Mark {
  const day = fill.counted_on ?? (daily ? fill.date : undefined)
  return { ts: day === undefined ? fill.ts : dayStart(day), text: fillLine(fill, daily), side: fill.side }
}

function sorted(fills: readonly FillRow[], curve: Curve, days: Days): (Mark | Unmarked)[] {
  const kept = new Set(days?.filter((day) => day.kept).map((day) => day.date))
  const stop = curveStop(curve.points)
  const last = lastDrawn(curve.points)
  const isDrawn = (mark: Mark, isMoved: boolean) =>
    stop === null || (isMoved ? last !== null && mark.ts <= pointOf(last).ts : mark.ts < pointOf(stop).ts)
  return fills.map((fill) => {
    if (!kept.has(fill.counted_on ?? fill.date)) {
      return 'day'
    }
    const mark = markOf(fill, curve.resolution === 'day')
    return isDrawn(mark, fill.counted_on !== undefined) ? mark : 'stop'
  })
}

function marksIn(found: readonly (Mark | Unmarked)[]): Mark[] {
  return found.filter((each) => typeof each !== 'string')
}

function unmarkedIn(found: readonly (Mark | Unmarked)[]): string | null {
  const causes = [
    ['day', 'on days this view leaves out'],
    ['stop', 'after the curve stops'],
  ] as const
  const parts = causes.flatMap(([cause, words]) => {
    const count = found.filter((each) => each === cause).length
    return count > 0 ? [`${counted(count, 'fills')} ${words}`] : []
  })
  return parts.length > 0 ? `Not marked: ${parts.join(' and ')}` : null
}

export function fillMarks(fills: readonly FillRow[], curve: Curve, days: Days): Mark[] {
  return marksIn(sorted(fills, curve, days))
}

export function unmarkedText(fills: readonly FillRow[], curve: Curve, days: Days): string | null {
  return days === undefined ? null : unmarkedIn(sorted(fills, curve, days))
}

function curveStream(points: readonly LinePoint[]): Stream<number | null> {
  return { basis: [points], count: points.length, tsAt: (at) => points[at].ts, sampleAt: (at) => points[at].value }
}

function curveIndicators(points: readonly LinePoint[], chosen: readonly IndicatorKey[]): readonly IndicatorLine[] {
  return createIndicatorBook().read(chosen, { closes: curveStream(points), vwap: null }).lines
}

export interface Fall {
  from: string
  to: string
}

function bandOf(fall: Fall | null | undefined): Band | null | undefined {
  return fall ? { from: dayStart(fall.from), to: dayStart(fall.to) } : fall
}

export function EquityChart({
  curve,
  fills,
  days,
  indicators = NONE,
  fall,
  unit = RUPEES,
  note = null,
  reading = null,
}: {
  curve: EquityCurve | undefined
  fills: FillRow[] | undefined
  days: DayRow[] | undefined
  indicators?: readonly IndicatorKey[]
  fall?: Fall | null
  unit?: CurveUnit
  note?: string | null
  reading?: string | null
}) {
  const band = useMemo(() => bandOf(fall), [fall])
  const points = useMemo(() => inUnit(drawnPart(curve?.points ?? []).map(pointOf), unit), [curve, unit])
  const lines = useMemo(() => curveIndicators(points, indicators), [points, indicators])
  const marks = useMemo(
    () => (fills === undefined || curve === undefined ? NO_MARKS : fillMarks(fills, curve, days)),
    [fills, curve, days],
  )
  const unmarked = useMemo(
    () => (fills === undefined || curve === undefined ? null : unmarkedText(fills, curve, days)),
    [fills, curve, days],
  )
  const thinned = curve?.thinned !== undefined
  const drawAll = thinned && marks.length > 0 ? DRAW_ALL : null
  return (
    <PriceChart
      label="Equity"
      points={points}
      marks={marks}
      price={unit.text}
      step={unit.step}
      indicators={lines}
      band={band}
      zoomNote={thinned ? null : undefined}
      notes={[drawAll, note, unmarked].filter((each) => each !== null)}
      reading={reading}
    />
  )
}
