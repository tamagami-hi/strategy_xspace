import { createElement } from 'react'
import { vi } from 'vitest'
import type { Figure } from '../../src/charts/PlotlyFigure'

const series = { setData: vi.fn(), update: vi.fn(), applyOptions: vi.fn(), priceScale: () => ({ applyOptions: vi.fn() }) }
const shade = { setData: vi.fn(), applyOptions: vi.fn(), priceScale: () => ({ applyOptions: vi.fn() }) }
const markers = { setMarkers: vi.fn() }
const scale = {
  fitContent: vi.fn(),
  applyOptions: vi.fn(),
  options: () => ({ barSpacing: 6 }),
  width: () => 1200,
  timeToCoordinate: (time: number) => time,
  getVisibleRange: () => ({ from: Number.NEGATIVE_INFINITY, to: Number.POSITIVE_INFINITY }),
  subscribeVisibleLogicalRangeChange: vi.fn(),
  subscribeSizeChange: vi.fn(),
}
const made = {
  addSeries: vi.fn((kind: string) => (kind === 'histogram' ? shade : series)),
  remove: vi.fn(),
  applyOptions: vi.fn(),
  timeScale: () => scale,
  subscribeCrosshairMove: vi.fn(),
}

export const chart = { series, shade, markers, made }
export const drawn: { label: string; figure: Figure }[] = []

export function fakeCharts() {
  return {
    createChart: vi.fn(() => made),
    createSeriesMarkers: vi.fn(() => markers),
    LineSeries: 'line',
    HistogramSeries: 'histogram',
    CandlestickSeries: 'candles',
  }
}

export function fakeFigure() {
  return {
    PlotlyFigure: ({ label, figure }: { label: string; figure: Figure }) => {
      drawn.push({ label, figure })
      return createElement('div', { role: 'img', 'aria-label': label })
    },
  }
}

export function resetCharts() {
  series.setData.mockClear()
  shade.setData.mockClear()
  made.addSeries.mockClear()
  markers.setMarkers.mockClear()
  drawn.length = 0
}
