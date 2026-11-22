import { afterEach, describe, expect, it } from 'vitest'
import { breakdownFigure } from '../../src/charts/BreakdownBars'
import { calendarFigure } from '../../src/charts/CalendarHeatmap'
import { compareFigure } from '../../src/charts/CompareEquity'
import type { Figure } from '../../src/charts/PlotlyFigure'
import { histogramFigure } from '../../src/charts/ReturnHistogram'
import { hourFigure, spreadFigure } from '../../src/results/slippage/SlippageCharts'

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
    expect(marginOf(breakdownFigure('DTE', []))).toEqual(margin)
    expect(marginOf(spreadFigure([]))).toEqual(margin)
    expect(marginOf(compareFigure({ runs: [], dates: [], daily: {} } as never))).toEqual(margin)
    expect(marginOf(calendarFigure([]))).toEqual(margin)
    expect(marginOf(histogramFigure([], null))).toEqual(margin)
    expect(marginOf(hourFigure([], true))).toEqual({ ...margin, t: 50 })
  })

  it('reads the root font size when it draws, not once', () => {
    rootFont('16px')
    expect(marginOf(breakdownFigure('DTE', []))).toEqual({ l: 48, r: 16, t: 16, b: 40 })
    rootFont('12px')
    expect(marginOf(breakdownFigure('DTE', []))).toEqual({ l: 36, r: 12, t: 12, b: 30 })
    expect(marginOf(hourFigure([], false))).toEqual({ l: 36, r: 12, t: 30, b: 30 })
  })
})
