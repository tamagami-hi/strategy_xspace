import { useMemo } from 'react'
import type { DayRow, EquityCurve, EquityPoint, FillRow } from '../api/types'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import type { Mark } from './fillMarks'
import { type LinePoint, PriceChart } from './PriceChart'

const NO_MARKS: Mark[] = []

function dayStart(date: string) {
  return Date.parse(`${date}T00:00:00+05:30`)
}

function pointOf({ ts, date, equity_paise: value }: EquityPoint): LinePoint {
  return { ts: ts ?? dayStart(date), value }
}

function fillLine({ ts, date, side, quantity, leg, reason }: FillRow, daily: boolean) {
  const when = daily ? date : `${date} ${istSeconds(ts)}`
  return `${when} ${side} ${quantity}, leg ${leg + 1}, ${reason}`
}

function markOf(fill: FillRow, daily: boolean): Mark {
  return { ts: daily ? dayStart(fill.date) : fill.ts, text: fillLine(fill, daily), side: fill.side }
}

export function fillMarks(fills: FillRow[], daily: boolean, days: Pick<DayRow, 'date' | 'kept'>[] | undefined) {
  const kept = new Set(days?.filter((day) => day.kept).map((day) => day.date))
  return fills.filter((fill) => !daily || kept.has(fill.date)).map((fill) => markOf(fill, daily))
}

export function EquityChart({
  curve,
  fills,
  days,
}: {
  curve: EquityCurve | undefined
  fills: FillRow[] | undefined
  days: DayRow[] | undefined
}) {
  const points = useMemo(() => curve?.points.map(pointOf) ?? [], [curve])
  const marks = useMemo(
    () => (fills === undefined ? NO_MARKS : fillMarks(fills, curve?.resolution === 'day', days)),
    [fills, curve, days],
  )
  return <PriceChart label="Equity" points={points} marks={marks} price={formatRupees} />
}
