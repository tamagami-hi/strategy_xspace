import { createElement } from 'react'
import { vi } from 'vitest'
import type { Figure } from '../../src/charts/PlotlyFigure'

const series = { setData: vi.fn(), update: vi.fn(), applyOptions: vi.fn() }
const markers = { setMarkers: vi.fn() }
const scale = { fitContent: vi.fn(), applyOptions: vi.fn(), options: () => ({ barSpacing: 6 }), width: () => 0 }
const made = {
  addSeries: vi.fn(() => series),
  remove: vi.fn(),
  applyOptions: vi.fn(),
  timeScale: () => scale,
  subscribeCrosshairMove: vi.fn(),
}

export const chart = { series, markers, made }
export const drawn: { label: string; figure: Figure }[] = []

export function fakeCharts() {
  return {
    createChart: vi.fn(() => made),
    createSeriesMarkers: vi.fn(() => markers),
    LineSeries: 'line',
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
  made.addSeries.mockClear()
  markers.setMarkers.mockClear()
  drawn.length = 0
}
