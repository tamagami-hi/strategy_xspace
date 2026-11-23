import { act, render, waitFor } from '@testing-library/react'
import type { ReactElement } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { BreakdownBars } from '../../src/charts/BreakdownBars'
import { CalendarHeatmap } from '../../src/charts/CalendarHeatmap'
import { CompareEquity } from '../../src/charts/CompareEquity'
import { ReturnHistogram } from '../../src/charts/ReturnHistogram'
import { SlippageCharts } from '../../src/results/slippage/SlippageCharts'
import { SLIPPAGE } from '../results/fixtures'
import { drawn, resetCharts } from '../results/plotting'
import { chartColour, chooseTheme, themeSheet } from './themeSheet'

vi.mock('../../src/charts/PlotlyFigure', async () => (await import('../results/plotting')).fakeFigure())

interface Trace {
  marker?: { color?: unknown }
  line?: { color?: string }
  colorscale?: [number, string][]
}

type Theme = 'light' | 'dark'

const COMPARISON = {
  runs: [{ run_id: 'a', name: 'straddle' }],
  dates: ['2026-10-19', '2026-10-20'],
  daily: { a: [100, -50] },
}

const CHARTS: [string, ReactElement, (trace: Trace, theme: Theme) => unknown, (theme: Theme) => unknown][] = [
  [
    'Net P&L by DTE',
    <BreakdownBars name="DTE" rows={[{ key: '0', net_pnl_paise: -500 }] as never} />,
    (trace) => trace.marker?.color,
    (theme) => [chartColour('--chart-loss', theme)],
  ],
  [
    'Calendar of daily P&L',
    <CalendarHeatmap days={[{ date: '2026-10-19', status: 'traded', net_pnl_paise: 100, removed_by: null }]} />,
    (trace) => trace.colorscale?.[0][1],
    (theme) => chartColour('--chart-diverging-1', theme),
  ],
  [
    'Return histogram',
    <ReturnHistogram days={[{ net_pnl_paise: 100, kept: true }]} capitalPaise={null} />,
    (trace) => trace.marker?.color,
    (theme) => chartColour('--chart-series-1', theme),
  ],
  [
    'Equity curves',
    <CompareEquity comparison={COMPARISON as never} />,
    (trace) => trace.line?.color,
    (theme) => chartColour('--chart-series-1', theme),
  ],
  [
    'Slippage by time of day',
    <SlippageCharts analysis={SLIPPAGE as never} />,
    (trace) => trace.marker?.color,
    (theme) => chartColour('--chart-series-1', theme),
  ],
]

function latest(label: string) {
  const figure = drawn.filter((each) => each.label === label).at(-1)?.figure
  return (figure?.data[0] ?? {}) as Trace
}

describe("the app's own charts on a theme switch", () => {
  let removeSheet: () => void

  beforeEach(() => {
    resetCharts()
    removeSheet = themeSheet()
    chooseTheme('light')
  })

  afterEach(() => {
    removeSheet()
    chooseTheme(null)
  })

  for (const [label, chart, colourOf, expected] of CHARTS) {
    it(`draws ${label} again in the other theme's palette`, async () => {
      render(chart)
      expect(colourOf(latest(label), 'light')).toEqual(expected('light'))
      act(() => chooseTheme('dark'))
      await waitFor(() => expect(colourOf(latest(label), 'dark')).toEqual(expected('dark')))
      expect(expected('dark')).not.toEqual(expected('light'))
    })
  }
})
