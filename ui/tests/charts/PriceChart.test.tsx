import { act, render, waitFor } from '@testing-library/react'
import { createRef } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { IST_SHIFT_S, type PriceChartHandle, PriceChart, chartTime } from '../../src/charts/PriceChart'
import { TOKEN_VALUES, chartColour, chooseTheme, themeSheet } from './themeSheet'

const chart = vi.hoisted(() => {
  const series = { setData: vi.fn(), update: vi.fn(), applyOptions: vi.fn() }
  const markers = { setMarkers: vi.fn() }
  const made = {
    addSeries: vi.fn(() => series),
    remove: vi.fn(),
    applyOptions: vi.fn(),
    timeScale: () => ({ fitContent: vi.fn() }),
  }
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

describe('PriceChart in both themes', () => {
  let removeSheet: () => void

  beforeEach(() => {
    vi.clearAllMocks()
    removeSheet = themeSheet()
    chooseTheme('light')
  })

  afterEach(() => {
    removeSheet()
    chooseTheme(null)
  })

  it("draws in the theme's colours and figures font, its fills' labels in the text-grade gain and loss, and takes the other theme without drawing its data again", async () => {
    render(
      <PriceChart
        label="Equity"
        points={[{ ts: AT, value: 25000 }]}
        marks={[
          { ts: AT, text: 'sell leg 1', side: 'sell' },
          { ts: AT, text: 'buy leg 1', side: 'buy' },
        ]}
      />,
    )
    const [, created] = chart.createChart.mock.calls[0] as unknown as [unknown, { layout: { textColor: string; fontFamily: string } }]
    expect(created.layout).toMatchObject({ textColor: TOKEN_VALUES.light['--color-muted'], fontFamily: TOKEN_VALUES.light['--font-mono'] })
    expect(chart.series.applyOptions).toHaveBeenLastCalledWith(expect.objectContaining({ color: chartColour('--chart-series-1', 'light') }))
    expect(chart.markers.setMarkers).toHaveBeenLastCalledWith([
      expect.objectContaining({ color: TOKEN_VALUES.light['--color-loss'] }),
      expect.objectContaining({ color: TOKEN_VALUES.light['--color-gain'] }),
    ])
    chart.series.setData.mockClear()
    act(() => chooseTheme('dark'))
    await waitFor(() =>
      expect(chart.made.applyOptions).toHaveBeenLastCalledWith(
        expect.objectContaining({
          layout: expect.objectContaining({ textColor: TOKEN_VALUES.dark['--color-muted'] }),
          grid: expect.objectContaining({ horzLines: { color: TOKEN_VALUES.dark['--color-border'] } }),
        }),
      ),
    )
    expect(chart.series.applyOptions).toHaveBeenLastCalledWith(expect.objectContaining({ color: chartColour('--chart-series-1', 'dark') }))
    expect(chart.markers.setMarkers).toHaveBeenLastCalledWith([
      expect.objectContaining({ color: TOKEN_VALUES.dark['--color-loss'] }),
      expect.objectContaining({ color: TOKEN_VALUES.dark['--color-gain'] }),
    ])
    expect(chart.createChart).toHaveBeenCalledOnce()
    expect(chart.series.setData).not.toHaveBeenCalled()
  })

  it('colours candles up in the gain and down in the loss', () => {
    render(<PriceChart label="Bars" bars={[{ ts: AT, open: 1, high: 3, low: 0, close: 2 }]} />)
    expect(chart.series.applyOptions).toHaveBeenLastCalledWith(
      expect.objectContaining({ upColor: chartColour('--chart-gain', 'light'), downColor: chartColour('--chart-loss', 'light') }),
    )
  })
})
