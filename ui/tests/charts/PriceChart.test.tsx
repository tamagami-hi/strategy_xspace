import { render } from '@testing-library/react'
import { createRef } from 'react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { IST_SHIFT_S, type PriceChartHandle, PriceChart, chartTime } from '../../src/charts/PriceChart'

const chart = vi.hoisted(() => {
  const series = { setData: vi.fn(), update: vi.fn(), applyOptions: vi.fn() }
  const markers = { setMarkers: vi.fn() }
  const made = { addSeries: vi.fn(() => series), remove: vi.fn(), timeScale: () => ({ fitContent: vi.fn() }) }
  return { series, markers, made, createChart: vi.fn(() => made), createSeriesMarkers: vi.fn(() => markers) }
})

vi.mock('lightweight-charts', () => ({
  createChart: chart.createChart,
  createSeriesMarkers: chart.createSeriesMarkers,
  LineSeries: 'line',
  CandlestickSeries: 'candles',
}))

const AT = Date.UTC(2026, 9, 30, 4, 0)

describe('PriceChart', () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  it('shows times as IST, and draws an absent value as a break, never a zero', () => {
    render(
      <PriceChart
        label="Spot"
        points={[
          { ts: AT, value: 25000 },
          { ts: AT + 1000, value: null },
          { ts: AT + 2000, value: 25010 },
        ]}
      />,
    )
    expect(chartTime(AT)).toBe(AT / 1000 + IST_SHIFT_S)
    expect(chart.series.setData).toHaveBeenCalledWith([
      { time: chartTime(AT), value: 25000, color: 'transparent' },
      { time: chartTime(AT + 1000) },
      { time: chartTime(AT + 2000), value: 25010 },
    ])
  })

  it('hides the segment across an absent point appended later, for a line series joins across whitespace', () => {
    const handle = createRef<PriceChartHandle>()
    render(<PriceChart ref={handle} label="Spot" points={[{ ts: AT, value: 25000 }]} />)
    handle.current?.append([
      { ts: AT + 1000, value: null },
      { ts: AT + 2000, value: 25010 },
    ])
    expect(chart.series.update.mock.calls.map(([datum]) => datum)).toEqual([
      { time: chartTime(AT), value: 25000, color: 'transparent' },
      { time: chartTime(AT + 1000) },
      { time: chartTime(AT + 2000), value: 25010 },
    ])
  })

  it('appends through its handle without redrawing, and marks fills', () => {
    const handle = createRef<PriceChartHandle>()
    render(
      <PriceChart
        ref={handle}
        label="Spot"
        points={[{ ts: AT, value: 25000 }]}
        marks={[{ ts: AT, text: 'sell CE', side: 'sell' }]}
      />,
    )
    chart.series.setData.mockClear()
    handle.current?.append([{ ts: AT + 1000, value: 25001 }])
    expect(chart.series.update).toHaveBeenCalledWith({ time: chartTime(AT + 1000), value: 25001 })
    expect(chart.series.setData).not.toHaveBeenCalled()
    expect(chart.markers.setMarkers).toHaveBeenCalledWith([
      expect.objectContaining({ time: chartTime(AT), text: 'sell CE', position: 'aboveBar' }),
    ])
  })

  it('draws bars as candles and removes the chart on leaving', () => {
    const { unmount } = render(
      <PriceChart label="Bars" bars={[{ ts: AT, open: 1, high: 3, low: 0, close: 2 }]} />,
    )
    expect(chart.made.addSeries).toHaveBeenCalledWith('candles', expect.anything())
    expect(chart.series.setData).toHaveBeenCalledWith([{ time: chartTime(AT), open: 1, high: 3, low: 0, close: 2 }])
    unmount()
    expect(chart.made.remove).toHaveBeenCalledOnce()
  })
})
