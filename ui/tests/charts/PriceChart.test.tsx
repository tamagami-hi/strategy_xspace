import { act, render, screen, waitFor } from '@testing-library/react'
import { createRef } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { IST_SHIFT_S, chartTime } from '../../src/charts/chartTime'
import { type PriceChartHandle, PriceChart } from '../../src/charts/PriceChart'
import { TOKEN_VALUES, chartColour, chooseTheme, themeSheet } from './themeSheet'

const chart = vi.hoisted(() => {
  const series = { setData: vi.fn(), update: vi.fn(), applyOptions: vi.fn() }
  const markers = { setMarkers: vi.fn() }
  const scale = {
    fitContent: vi.fn(),
    applyOptions: vi.fn(),
    options: () => ({ barSpacing: 6 }),
    width: () => 600,
    timeToCoordinate: vi.fn((_time: number): number | null => null),
  }
  const pointed: { at: ((param: object) => void) | null } = { at: null }
  const made = {
    addSeries: vi.fn(() => series),
    remove: vi.fn(),
    applyOptions: vi.fn(),
    timeScale: () => scale,
    subscribeCrosshairMove: vi.fn((handler: (param: object) => void) => {
      pointed.at = handler
    }),
  }
  return { series, markers, scale, pointed, made, createChart: vi.fn(() => made), createSeriesMarkers: vi.fn(() => markers) }
})

vi.mock('lightweight-charts', () => ({
  createChart: chart.createChart,
  createSeriesMarkers: chart.createSeriesMarkers,
  LineSeries: 'line',
  CandlestickSeries: 'candles',
}))

const AT = Date.UTC(2026, 9, 30, 4, 0)
const SECOND = 1000

const MARKED_X = 40
const LONG_CURVE = 100_000

function pointAt(x: number | null, y = 30) {
  act(() => chart.pointed.at?.({ point: x === null ? undefined : { x, y } }))
}

function seconds(count: number) {
  return Array.from({ length: count }, (_, at) => ({ ts: AT + at * SECOND, value: 25000 + at }))
}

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

  it('appends through its handle without redrawing or refitting, and marks fills without words', () => {
    const handle = createRef<PriceChartHandle>()
    render(
      <PriceChart
        ref={handle}
        label="Spot"
        points={[{ ts: AT, value: 25000 }]}
        marks={[{ ts: AT, text: '09:30:00 sell 65, leg 1, entry', side: 'sell' }]}
      />,
    )
    chart.series.setData.mockClear()
    chart.scale.fitContent.mockClear()
    chart.scale.applyOptions.mockClear()
    handle.current?.append([{ ts: AT + 1000, value: 25001 }])
    expect(chart.series.update).toHaveBeenCalledWith({ time: chartTime(AT + 1000), value: 25001 })
    expect(chart.series.setData).not.toHaveBeenCalled()
    expect(chart.scale.fitContent).not.toHaveBeenCalled()
    expect(chart.scale.applyOptions).not.toHaveBeenCalled()
    expect(chart.markers.setMarkers).toHaveBeenCalledWith([
      { time: chartTime(AT), position: 'aboveBar', shape: 'arrowDown', color: expect.any(String) },
    ])
  })

  it('fits a finished curve to its width from its first point each time its data is set', () => {
    const { rerender } = render(<PriceChart label="Equity" points={seconds(3)} />)
    expect(chart.scale.fitContent).toHaveBeenCalledOnce()
    expect(chart.series.setData.mock.invocationCallOrder[0]).toBeLessThan(chart.scale.fitContent.mock.invocationCallOrder[0])
    rerender(<PriceChart label="Equity" points={seconds(4)} />)
    expect(chart.scale.fitContent).toHaveBeenCalledTimes(2)
  })

  it('can draw a curve of any length across its width, so a long one is never cut to its last points', () => {
    render(<PriceChart label="Equity" points={seconds(3)} />)
    const [, created] = chart.createChart.mock.calls[0] as unknown as [unknown, { timeScale: { minBarSpacing: number } }]
    expect(created.timeScale.minBarSpacing * LONG_CURVE).toBeLessThan(chart.scale.width())
  })

  it('never applies a spacing limit again after it, which the library would take as a spacing to set and undo the fit', () => {
    render(<PriceChart label="Equity" points={seconds(3)} />)
    const applied = chart.made.applyOptions.mock.calls as unknown as [{ timeScale: object }][]
    expect(applied.length).toBeGreaterThan(0)
    expect(applied.every(([options]) => !('minBarSpacing' in options.timeScale))).toBe(true)
  })

  it('keeps a live chart too short to fill its width at the default spacing, and fits it once it would fill', () => {
    const handle = createRef<PriceChartHandle>()
    const { rerender } = render(<PriceChart ref={handle} label="Spot" points={seconds(2)} />)
    expect(chart.scale.fitContent).not.toHaveBeenCalled()
    expect(chart.scale.applyOptions).toHaveBeenLastCalledWith({ barSpacing: 6 })
    rerender(<PriceChart ref={handle} label="Spot" points={seconds(100)} />)
    expect(chart.scale.fitContent).toHaveBeenCalledOnce()
  })

  it("lists the fills of the mark nearest the pointer in a tooltip, six at most and then how many more, and nothing away from a mark", () => {
    const marks = Array.from({ length: 8 }, (_, at) => ({
      ts: AT,
      side: at % 2 === 0 ? ('sell' as const) : ('buy' as const),
      text: `fill ${at + 1}`,
    }))
    chart.scale.timeToCoordinate.mockImplementation((time) => (time === chartTime(AT) ? MARKED_X : MARKED_X * 10))
    render(<PriceChart label="Equity" points={seconds(3)} marks={marks} />)
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()
    pointAt(MARKED_X + 3)
    const tip = screen.getByRole('tooltip')
    expect([...tip.children].map((line) => line.textContent)).toEqual([
      'fill 1',
      'fill 2',
      'fill 3',
      'fill 4',
      'fill 5',
      'fill 6',
      'and 2 more',
    ])
    pointAt(MARKED_X * 5)
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()
    pointAt(MARKED_X)
    expect(screen.getByRole('tooltip')).toBeInTheDocument()
    pointAt(null)
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()
  })

  it("turns the tooltip toward the chart's middle, so a mark near an edge keeps it inside the chart", () => {
    const far = { x: 700, y: 500 }
    chart.scale.timeToCoordinate.mockImplementation((time) => (time === chartTime(AT) ? far.x : null))
    render(<PriceChart label="Equity" points={seconds(3)} marks={[{ ts: AT, side: 'buy', text: 'fill 1' }]} />)
    pointAt(far.x, far.y)
    expect(screen.getByRole('tooltip')).toHaveAttribute('data-across', 'before')
    expect(screen.getByRole('tooltip')).toHaveAttribute('data-down', 'above')
    pointAt(null)
    chart.scale.timeToCoordinate.mockImplementation((time) => (time === chartTime(AT) ? MARKED_X : null))
    pointAt(MARKED_X)
    expect(screen.getByRole('tooltip')).toHaveAttribute('data-across', 'after')
    expect(screen.getByRole('tooltip')).toHaveAttribute('data-down', 'below')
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

  it("draws in the theme's colours and figures font, its fills' marks in the chart gain and loss, and takes the other theme without drawing its data again", async () => {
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
      expect.objectContaining({ color: chartColour('--chart-loss', 'light') }),
      expect.objectContaining({ color: chartColour('--chart-gain', 'light') }),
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
      expect.objectContaining({ color: chartColour('--chart-loss', 'dark') }),
      expect.objectContaining({ color: chartColour('--chart-gain', 'dark') }),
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
