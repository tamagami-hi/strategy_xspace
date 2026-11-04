import { useMemo } from 'react'
import type { BreakdownRow } from '../api/types'
import { formatRupees } from '../format/rupees'
import { COMPACT_MARGIN, token } from './figures'
import { type Figure, PlotlyFigure } from './PlotlyFigure'

const PAISE_PER_RUPEE = 100

function rupees(net: number | null) {
  return net === null ? null : net / PAISE_PER_RUPEE
}

export function breakdownFigure(name: string, rows: BreakdownRow[]): Figure {
  const color = rows.map((row) => token((row.net_pnl_paise ?? 0) < 0 ? '--color-problem' : '--color-gain'))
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
      margin: COMPACT_MARGIN,
      xaxis: { type: 'category', title: { text: name } },
      yaxis: { title: { text: 'Net P&L, ₹' } },
    },
  }
}

export function BreakdownBars({ name, rows }: { name: string; rows: BreakdownRow[] }) {
  const figure = useMemo(() => breakdownFigure(name, rows), [name, rows])
  return <PlotlyFigure label={`Net P&L by ${name}`} figure={figure} />
}
