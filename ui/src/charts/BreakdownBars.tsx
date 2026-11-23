import { useMemo } from 'react'
import type { BreakdownRow } from '../api/types'
import { formatRupees } from '../format/rupees'
import { type ChartTheme, useChartTheme } from './chartTheme'
import { compactMargin } from './figures'
import { type Figure, PlotlyFigure } from './PlotlyFigure'

const PAISE_PER_RUPEE = 100

function rupees(net: number | null) {
  return net === null ? null : net / PAISE_PER_RUPEE
}

export function breakdownFigure(name: string, rows: BreakdownRow[], theme: ChartTheme): Figure {
  const color = rows.map((row) => ((row.net_pnl_paise ?? 0) < 0 ? theme.loss : theme.gain))
  const hovertext = rows.map((row) => (row.net_pnl_paise === null ? '' : formatRupees(row.net_pnl_paise)))
  return {
    data: [
      {
        type: 'bar',
        x: rows.map((row) => row.key),
        y: rows.map((row) => rupees(row.net_pnl_paise)),
        hovertext,
        hoverinfo: 'x+text',
        marker: { color },
      },
    ],
    layout: {
      margin: compactMargin(),
      xaxis: { type: 'category', title: { text: name } },
      yaxis: { title: { text: 'Net P&L, ₹' } },
    },
  }
}

export function BreakdownBars({ name, rows }: { name: string; rows: BreakdownRow[] }) {
  const theme = useChartTheme()
  const figure = useMemo(() => breakdownFigure(name, rows, theme), [name, rows, theme])
  return <PlotlyFigure label={`Net P&L by ${name}`} figure={figure} />
}
