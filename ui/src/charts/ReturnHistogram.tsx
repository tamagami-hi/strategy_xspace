import { useMemo } from 'react'
import type { DayRow } from '../api/types'
import { COMPACT_MARGIN, token } from './figures'
import { type Figure, PlotlyFigure } from './PlotlyFigure'

const PAISE_PER_RUPEE = 100
const PERCENT = 100

type HistogramDay = Pick<DayRow, 'net_pnl_paise'>

export function histogramFigure(days: HistogramDay[], capitalPaise: number | null): Figure {
  const known = days.flatMap((day) => (day.net_pnl_paise === null ? [] : [day.net_pnl_paise]))
  const x = known.map((net) => (capitalPaise === null ? net / PAISE_PER_RUPEE : (net / capitalPaise) * PERCENT))
  const text = capitalPaise === null ? 'Daily P&L, ₹ (a return needs capital)' : 'Daily return, % of capital'
  return {
    data: [{ type: 'histogram', x, marker: { color: token('--color-accent') } }],
    layout: { margin: COMPACT_MARGIN, bargap: 0.05, xaxis: { title: { text } }, yaxis: { title: { text: 'Days' } } },
  }
}

export function ReturnHistogram({ days, capitalPaise }: { days: HistogramDay[]; capitalPaise: number | null }) {
  const figure = useMemo(() => histogramFigure(days, capitalPaise), [days, capitalPaise])
  return <PlotlyFigure label="Return histogram" figure={figure} />
}
