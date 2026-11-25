import { useMemo } from 'react'
import type { Comparison } from '../api/types/analyses'
import { type ChartTheme, useChartTheme } from './chartTheme'
import { compactMargin } from './figures'
import { type Figure, PlotlyFigure } from './PlotlyFigure'

const PAISE_PER_RUPEE = 100

function runningRupees(series: (number | null)[], dates: string[], filtered: ReadonlySet<string>) {
  let equity = 0
  return series.map((net, at) => {
    if (net === null && !filtered.has(dates[at])) {
      return null
    }
    equity += net ?? 0
    return equity / PAISE_PER_RUPEE
  })
}

export function compareFigure({ runs, dates, daily, filtered }: Comparison, theme: ChartTheme): Figure {
  return {
    data: runs.map((run, at) => ({
      type: 'scatter',
      mode: 'lines',
      name: run.name,
      x: dates,
      y: runningRupees(daily[run.run_id] ?? [], dates, new Set(filtered?.[run.run_id])),
      line: { color: theme.series[at] },
      connectgaps: false,
    })),
    layout: {
      margin: compactMargin(),
      hovermode: 'x unified',
      xaxis: { showspikes: true },
      yaxis: { title: { text: 'Net P&L, ₹' } },
    },
  }
}

export function CompareEquity({ comparison }: { comparison: Comparison }) {
  const theme = useChartTheme()
  const figure = useMemo(() => compareFigure(comparison, theme), [comparison, theme])
  return <PlotlyFigure label="Equity curves" figure={figure} />
}
