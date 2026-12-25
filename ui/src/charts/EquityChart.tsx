import { useMemo } from 'react'
import type { DayRow, EquityCurve, EquityPoint, FillRow } from '../api/types'
import { istSeconds } from '../format/time'
import { type IndicatorKey, type IndicatorLine, createIndicatorBook } from '../replay/charts/indicatorLines'
import type { Stream } from '../replay/charts/indicatorRun'
import { curveStop, drawnPart } from './curve'
import { type CurveUnit, RUPEES } from './curveUnit'
import type { Mark } from './fillMarks'
import { type Band, type LinePoint, PriceChart } from './PriceChart'

const NO_MARKS: Mark[] = []
const NONE: readonly IndicatorKey[] = []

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
  return `${when} ${side} ${quantity}, leg ${leg + 1}, ${reason}${ordersText(fill)}`
}

function markOf(fill: FillRow, daily: boolean): Mark {
  return { ts: daily ? dayStart(fill.date) : fill.ts, text: fillLine(fill, daily), side: fill.side }
}

export function fillMarks(
  fills: FillRow[],
  curve: Pick<EquityCurve, 'resolution' | 'points'>,
  days: Pick<DayRow, 'date' | 'kept'>[] | undefined,
): Mark[] {
  const kept = new Set(days?.filter((day) => day.kept).map((day) => day.date))
  const stop = curveStop(curve.points)
  const end = stop === null ? Number.POSITIVE_INFINITY : pointOf(stop).ts
  return fills
    .filter((fill) => kept.has(fill.date))
    .map((fill) => markOf(fill, curve.resolution === 'day'))
    .filter((mark) => mark.ts < end)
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
  note,
}: {
  curve: EquityCurve | undefined
  fills: FillRow[] | undefined
  days: DayRow[] | undefined
  indicators?: readonly IndicatorKey[]
  fall?: Fall | null
  unit?: CurveUnit
  note?: string | null
}) {
  const band = useMemo(() => bandOf(fall), [fall])
  const points = useMemo(() => inUnit(drawnPart(curve?.points ?? []).map(pointOf), unit), [curve, unit])
  const lines = useMemo(() => curveIndicators(points, indicators), [points, indicators])
  const marks = useMemo(
    () => (fills === undefined || curve === undefined ? NO_MARKS : fillMarks(fills, curve, days)),
    [fills, curve, days],
  )
  return (
    <PriceChart
      label="Equity"
      points={points}
      marks={marks}
      price={unit.text}
      step={unit.step}
      indicators={lines}
      band={band}
      note={note}
    />
  )
}
