import { afterEach, describe, expect, it } from 'vitest'
import { breakdownFigure } from '../../src/charts/BreakdownBars'
import { calendarFigure } from '../../src/charts/CalendarHeatmap'
import { compareFigure } from '../../src/charts/CompareEquity'
import type { Figure } from '../../src/charts/PlotlyFigure'
import { histogramFigure } from '../../src/charts/ReturnHistogram'
import { hourFigure, spreadFigure } from '../../src/results/slippage/SlippageCharts'
import { surfaceFigure } from '../../src/pages/sweeps/SurfaceSection'
import { THEME } from './themes'

function rootFont(size: string) {
  document.documentElement.style.fontSize = size
}

function marginOf(figure: Figure) {
  return (figure.layout as { margin?: unknown } | undefined)?.margin
}

describe("the Plotly margins, from the page's root font size", () => {
  afterEach(() => rootFont(''))

  it('follows the root font size, as every other size on the page does', () => {
    rootFont('20px')
    const margin = { l: 60, r: 20, t: 20, b: 50 }
    expect(marginOf(breakdownFigure('DTE', [], THEME))).toEqual(margin)
    expect(marginOf(spreadFigure([], THEME))).toEqual(margin)
    expect(marginOf(compareFigure({ runs: [], dates: [], daily: {} } as never, THEME))).toEqual(margin)
    expect(marginOf(calendarFigure([], THEME))).toEqual(margin)
    expect(marginOf(histogramFigure([], null, THEME))).toEqual(margin)
    expect(marginOf(hourFigure([], true, THEME))).toEqual({ ...margin, t: 50 })
  })

  it('reads the root font size when it draws, not once', () => {
    rootFont('16px')
    expect(marginOf(breakdownFigure('DTE', [], THEME))).toEqual({ l: 48, r: 16, t: 16, b: 40 })
    rootFont('12px')
    expect(marginOf(breakdownFigure('DTE', [], THEME))).toEqual({ l: 36, r: 12, t: 12, b: 30 })
    expect(marginOf(hourFigure([], false, THEME))).toEqual({ l: 36, r: 12, t: 30, b: 30 })
  })
})

interface Trace {
  marker?: { color?: unknown; line?: unknown }
  line?: { color?: string; width?: number }
  colorscale?: unknown
  zmid?: number
}

function tracesOf(figure: Figure) {
  return figure.data as Trace[]
}

function scaleOf(colours: readonly string[]) {
  return colours.map((colour, at) => [at / (colours.length - 1), colour])
}

const HOUR = { hour: 9, fills: 2, slippage_paise: 300, spread_paise: 200, delay_paise: 100, percentage_paise: 50 }

describe("the app's own charts, in the theme they are drawn in", () => {
  it('colours a breakdown bar by its sign in the palette\'s gain and loss', () => {
    const rows = [
      { key: '0', net_pnl_paise: -500 },
      { key: '1', net_pnl_paise: 700 },
      { key: '2', net_pnl_paise: 0 },
    ]
    const [bars] = tracesOf(breakdownFigure('DTE', rows as never, THEME))
    expect(bars.marker?.color).toEqual([THEME.loss, THEME.gain, THEME.gain])
  })

  it('draws one series in the first slot of the palette, and several in its slots in order', () => {
    expect(tracesOf(histogramFigure([{ net_pnl_paise: 100, kept: true }], null, THEME))[0].marker?.color).toBe(THEME.series[0])
    expect(tracesOf(spreadFigure([{ from_paise: 0, to_paise: 100, fills: 3 }], THEME))[0].marker?.color).toBe(THEME.series[0])
    expect(tracesOf(hourFigure([HOUR as never], true, THEME)).map((trace) => trace.marker?.color)).toEqual(THEME.series.slice(0, 4))
    const comparison = {
      runs: [
        { run_id: 'a', name: 'straddle' },
        { run_id: 'b', name: 'strangle' },
      ],
      dates: ['2026-10-19'],
      daily: { a: [100], b: [200] },
    }
    expect(tracesOf(compareFigure(comparison as never, THEME)).map((trace) => trace.line?.color)).toEqual(THEME.series.slice(0, 2))
  })

  it('shades the calendar on the diverging scale about zero, and a sweep surface on the sequential one', () => {
    const [calendar] = tracesOf(calendarFigure([{ date: '2026-10-19', net_pnl_paise: 100, removed_by: null, status: 'traded' }], THEME))
    expect(calendar.colorscale).toEqual(scaleOf(THEME.diverging))
    expect(calendar.zmid).toBe(0)
    const surface = { unit: 'paise', x: { name: 'a', values: [1] }, y: { name: 'b', values: [2] }, z: [[5]], fixed: {} }
    const [heatmap] = tracesOf(surfaceFigure(surface as never, 'Net P&L', THEME))
    expect(heatmap.colorscale).toEqual(scaleOf(THEME.sequential))
  })
})
