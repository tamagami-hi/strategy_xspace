import { useMemo } from 'react'
import type { Comparison } from '../api/types/analyses'
import { COMPACT_MARGIN } from './figures'
import { type Figure, PlotlyFigure } from './PlotlyFigure'

const PAISE_PER_RUPEE = 100

function runningRupees(series: (number | null)[]) {
  let equity = 0
  return series.map((net) => {
    if (net === null) {
      return null
    }
    equity += net
    return equity / PAISE_PER_RUPEE
  })
}

export function compareFigure({ runs, dates, daily }: Comparison): Figure {
  return {
    data: runs.map((run) => ({
      type: 'scatter',
      mode: 'lines',
      name: run.name,
      x: dates,
      y: runningRupees(daily[run.run_id] ?? []),
      connectgaps: false,
    })),
    layout: { margin: COMPACT_MARGIN, yaxis: { title: { text: 'Net P&L, ₹' } } },
  }
}

export function CompareEquity({ comparison }: { comparison: Comparison }) {
  const figure = useMemo(() => compareFigure(comparison), [comparison])
  return <PlotlyFigure label="Equity curves" figure={figure} />
}
