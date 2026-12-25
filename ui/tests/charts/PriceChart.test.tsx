import { act, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { IST_SHIFT_S, chartTime } from '../../src/charts/chartTime'
import { PriceChart } from '../../src/charts/PriceChart'
import { TOKEN_VALUES, chartColour, chooseTheme, themeSheet } from './themeSheet'

const chart = vi.hoisted(() => {
  const series = { setData: vi.fn(), applyOptions: vi.fn(), priceScale: () => ({ applyOptions: vi.fn() }) }
  const shade = { setData: vi.fn(), applyOptions: vi.fn(), priceScale: () => ({ applyOptions: vi.fn() }) }
  const markers = { setMarkers: vi.fn() }
  const scale = {
    fitContent: vi.fn(),
    applyOptions: vi.fn(),
    width: () => 600,
    getVisibleRange: () => ({ from: Number.NEGATIVE_INFINITY, to: Number.POSITIVE_INFINITY }),
    subscribeVisibleLogicalRangeChange: vi.fn(),
    subscribeSizeChange: vi.fn(),
    timeToCoordinate: vi.fn((_time: number): number | null => null),
  }
  const pointed: { at: ((param: object) => void) | null } = { at: null }
  const made = {
    addSeries: vi.fn((kind: string) => (kind === 'histogram' ? shade : series)),
    remove: vi.fn(),
    applyOptions: vi.fn(),
    timeScale: () => scale,
    subscribeCrosshairMove: vi.fn((handler: (param: object) => void) => {
      pointed.at = handler
    }),
  }
  return { series, shade, markers, scale, pointed, made, createChart: vi.fn(() => made), createSeriesMarkers: vi.fn(() => markers) }
})

vi.mock('lightweight-charts', () => ({
  createChart: chart.createChart,
  createSeriesMarkers: chart.createSeriesMarkers,
  LineSeries: 'line',
  HistogramSeries: 'histogram',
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

  it('shades the days of a band behind the line, and takes the shade off when there is none', () => {
    const day = 86_400_000
    const from = Date.UTC(2026, 9, 27)
    const points = [
      { ts: from - 1, value: 1 },
      { ts: from, value: 2 },
      { ts: from + day, value: null },
      { ts: from + 2 * day - 1, value: 3 },
      { ts: from + 2 * day, value: 4 },
    ]
    const { rerender } = render(<PriceChart label="Equity" points={points} band={{ from, to: from + day }} />)
    expect(chart.made.addSeries.mock.calls.map(([kind]) => kind)).toEqual(['histogram', 'line'])
    expect(chart.shade.setData).toHaveBeenLastCalledWith([
      { time: chartTime(from), value: 1 },
      { time: chartTime(from + 2 * day - 1), value: 1 },
    ])
    rerender(<PriceChart label="Equity" points={points} band={null} />)
    expect(chart.shade.setData).toHaveBeenLastCalledWith([])
    expect(chart.made.addSeries).toHaveBeenCalledTimes(2)
  })

  it('never lets the shaded days rise over the curve while they are pointed at', () => {
    render(<PriceChart label="Equity" points={seconds(3)} band={{ from: AT, to: AT }} />)
    const [, created] = chart.createChart.mock.calls[0] as unknown as [unknown, { hoveredSeriesOnTop?: boolean }]
    expect(created.hoveredSeriesOnTop).toBe(false)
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

  it('draws a line, marks fills without words, and removes the chart on leaving', () => {
    const { unmount } = render(
      <PriceChart
        label="Equity"
        points={[{ ts: AT, value: 25000 }]}
        marks={[{ ts: AT, text: '09:30:00 sell 65, leg 1, entry', side: 'sell' }]}
      />,
    )
    expect(chart.made.addSeries).toHaveBeenCalledWith('line', expect.anything())
    expect(chart.markers.setMarkers).toHaveBeenCalledWith([
      { time: chartTime(AT), position: 'aboveBar', shape: 'arrowDown', color: expect.any(String) },
    ])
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
})
