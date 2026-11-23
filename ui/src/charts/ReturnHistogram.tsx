import { useMemo } from 'react'
import type { DayRow } from '../api/types'
import { type ChartTheme, useChartTheme } from './chartTheme'
import { compactMargin } from './figures'
import { type Figure, PlotlyFigure } from './PlotlyFigure'

const PAISE_PER_RUPEE = 100
const PERCENT = 100

type HistogramDay = Pick<DayRow, 'net_pnl_paise' | 'kept'>

export function histogramFigure(days: HistogramDay[], capitalPaise: number | null, theme: ChartTheme): Figure {
  const known = days.flatMap((day) => (day.kept && day.net_pnl_paise !== null ? [day.net_pnl_paise] : []))
  const x = known.map((net) => (capitalPaise === null ? net / PAISE_PER_RUPEE : (net / capitalPaise) * PERCENT))
  const text = capitalPaise === null ? 'Daily P&L, ₹ (a return needs capital)' : 'Daily return, % of capital'
  return {
    data: [{ type: 'histogram', x, marker: { color: theme.series[0] } }],
    layout: { margin: compactMargin(), bargap: 0.05, xaxis: { title: { text } }, yaxis: { title: { text: 'Days' } } },
  }
}

export function ReturnHistogram({ days, capitalPaise }: { days: HistogramDay[]; capitalPaise: number | null }) {
  const theme = useChartTheme()
  const figure = useMemo(() => histogramFigure(days, capitalPaise, theme), [days, capitalPaise, theme])
  return <PlotlyFigure label="Return histogram" figure={figure} />
}
