import { act, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import { PriceChart } from '../../src/charts/PriceChart'
import { BAR_WIDTH, PLOT_WIDTH, chartOf, resetCharts } from '../replay/lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const AT = Date.UTC(2026, 9, 30, 4, 0)
const MINUTE = 60_000
const MANY = 1000
const FEW = 20
const ZOOM_IN = 'Zoom in to see the fills'

const POINTS = Array.from({ length: MANY }, (_, at) => ({ ts: AT + at * MINUTE, value: 25_000 + at }))
const FILLS = POINTS.map(({ ts }, at) => ({ ts, side: at % 2 === 0 ? ('sell' as const) : ('buy' as const), text: `fill ${at + 1}` }))
const FIRST_FEW = { from: chartTime(AT), to: chartTime(AT + (FEW - 1) * MINUTE) }

function drawnArrows() {
  return chartOf('Equity')
    .marks()
    .filter(({ size }) => size !== 0)
}

function sidesKept() {
  return new Set(chartOf('Equity').marks().map(({ position }) => position))
}

function zoomTo(range: { from: number; to: number } | null) {
  act(() => chartOf('Equity').zoomTo(range))
}

describe('a chart of more fills than can be told apart', () => {
  beforeEach(resetCharts)

  it('draws no arrow and says to zoom in, brings them back zoomed in, and takes them away zoomed out', () => {
    render(<PriceChart label="Equity" points={POINTS} marks={FILLS} />)
    expect(drawnArrows()).toEqual([])
    expect(screen.getByText(ZOOM_IN)).toBeInTheDocument()
    zoomTo(FIRST_FEW)
    expect(drawnArrows()).toHaveLength(MANY)
    expect(screen.queryByText(ZOOM_IN)).not.toBeInTheDocument()
    zoomTo(null)
    expect(drawnArrows()).toEqual([])
    expect(screen.getByText(ZOOM_IN)).toBeInTheDocument()
  })

  it('never moves: the price scale keeps the room of both sides and the line below keeps its place', () => {
    render(<PriceChart label="Equity" points={POINTS} marks={FILLS} />)
    const line = screen.getByText(ZOOM_IN).closest('p')
    const both = new Set(['aboveBar', 'belowBar'])
    expect(sidesKept()).toEqual(both)
    zoomTo(FIRST_FEW)
    expect(sidesKept()).toEqual(both)
    expect(line).toBeInTheDocument()
    expect(line?.textContent).toBe('')
    expect(chartOf('Equity').scale.fitContent).toHaveBeenCalledOnce()
  })

  it('lists no fill on pointing while no arrow is drawn, and lists them again zoomed in', () => {
    render(<PriceChart label="Equity" points={POINTS} marks={FILLS} />)
    const point = () => act(() => chartOf('Equity').point({ point: { x: BAR_WIDTH, y: 30 } }))
    point()
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()
    zoomTo(FIRST_FEW)
    point()
    expect(screen.getByRole('tooltip')).toHaveTextContent('fill 2')
  })

  it('judges again when the chart takes another width', () => {
    const fills = FILLS.slice(0, 200)
    render(<PriceChart label="Equity" points={POINTS} marks={fills} />)
    expect(drawnArrows()).toHaveLength(200)
    act(() => chartOf('Equity').drawnAcross(PLOT_WIDTH / 5))
    expect(drawnArrows()).toEqual([])
    act(() => chartOf('Equity').drawnAcross(PLOT_WIDTH))
    expect(drawnArrows()).toHaveLength(200)
  })

  it('sets its arrows once while they stay told apart, however far the chart is moved', () => {
    render(<PriceChart label="Equity" points={POINTS} marks={FILLS} />)
    zoomTo(FIRST_FEW)
    const set = chartOf('Equity').markers.setMarkers.mock.calls.length
    zoomTo({ from: FIRST_FEW.from + 60, to: FIRST_FEW.to + 60 })
    zoomTo({ from: FIRST_FEW.from + 120, to: FIRST_FEW.to + 120 })
    expect(chartOf('Equity').markers.setMarkers).toHaveBeenCalledTimes(set)
  })

  it('has no line under a chart whose fills are always told apart', () => {
    const { container } = render(<PriceChart label="Equity" points={POINTS} marks={FILLS.slice(0, FEW)} />)
    expect(drawnArrows()).toHaveLength(FEW)
    expect(container.querySelector('p')).toBeNull()
  })

  it('says to zoom in when its fills crowd in one part, with the rest of the chart empty', () => {
    const { rerender } = render(<PriceChart label="Equity" points={POINTS} />)
    const { scale } = chartOf('Equity')
    scale.timeToCoordinate.mockImplementation((time: number) => 400 + (time - FIRST_FEW.from) / 60)
    rerender(<PriceChart label="Equity" points={POINTS} marks={FILLS.slice(0, 200)} />)
    expect(drawnArrows()).toEqual([])
    expect(screen.getByText(ZOOM_IN)).toBeInTheDocument()
    scale.timeToCoordinate.mockImplementation((time: number) => ((time - FIRST_FEW.from) / 60) * BAR_WIDTH)
    zoomTo({ from: FIRST_FEW.from, to: FIRST_FEW.from + 199 * 60 })
    expect(drawnArrows()).toHaveLength(200)
  })

  it('says what it is told of the fills on the same line, and in its own words when it has others for a crowd', () => {
    const { rerender } = render(<PriceChart label="Equity" points={POINTS} notes={['Marked from the first 500 of 1,000 fills', 'Not marked: 3 fills']} />)
    const line = screen.getByText('Marked from the first 500 of 1,000 fills').closest('p')
    expect(screen.getByText('Not marked: 3 fills').closest('p')).toBe(line)
    rerender(<PriceChart label="Equity" points={POINTS} marks={FILLS} />)
    expect(screen.getByText(ZOOM_IN).closest('p')).toBe(line)
    rerender(<PriceChart label="Equity" points={POINTS} marks={FILLS} zoomNote={null} notes={['Draw all the points']} />)
    expect(line).toHaveTextContent(/^Draw all the points$/)
    expect(drawnArrows()).toEqual([])
  })

  it('announces what it says of the fills, never how far the reading has come', () => {
    const { rerender } = render(<PriceChart label="Equity" points={POINTS} reading="Reading the fills: 500 of 1,000 so far" />)
    const progress = screen.getByText('Reading the fills: 500 of 1,000 so far')
    expect(progress.closest('[role=status], [role=alert], [aria-live]')).toBeNull()
    expect(screen.getByRole('status')).toHaveTextContent(/^$/)
    rerender(<PriceChart label="Equity" points={POINTS} marks={FILLS} />)
    expect(screen.getByRole('status')).toHaveTextContent(ZOOM_IN)
    expect(screen.queryByText(/^Reading/)).not.toBeInTheDocument()
  })
})

describe('a curve drawn in another unit', () => {
  const rupees = (value: number) => `₹${value}`
  const percent = (value: number) => `${value}%`
  const halved = POINTS.map(({ ts, value }) => ({ ts, value: value / 2 }))

  beforeEach(resetCharts)

  it('keeps its chart and the part in view, takes the words of the new unit and scales its prices again', () => {
    const { rerender } = render(<PriceChart label="Equity" points={POINTS} price={rupees} />)
    const chart = chartOf('Equity')
    rerender(<PriceChart label="Equity" points={halved} price={percent} step={0.01} />)
    expect(chartOf('Equity')).toBe(chart)
    expect(chart.scale.fitContent).toHaveBeenCalledOnce()
    expect(chart.data().map(({ value }) => value)).toEqual(halved.map(({ value }) => value))
    const [{ priceFormat }] = chart.series().applyOptions.mock.calls.findLast(([options]) => 'priceFormat' in options) ?? [{}]
    expect(priceFormat).toMatchObject({ type: 'custom', minMove: 0.01 })
    expect(priceFormat.formatter(5)).toBe('5%')
    expect(chart.series().priceScale().applyOptions).toHaveBeenLastCalledWith({ autoScale: true })
  })

  it('is fitted again when its times change', () => {
    const { rerender } = render(<PriceChart label="Equity" points={POINTS} />)
    rerender(<PriceChart label="Equity" points={POINTS.slice(0, FEW)} />)
    expect(chartOf('Equity').scale.fitContent).toHaveBeenCalledTimes(2)
  })
})
