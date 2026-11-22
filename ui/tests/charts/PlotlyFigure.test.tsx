import { render, screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { PlotlyFigure } from '../../src/charts/PlotlyFigure'

const plotly = vi.hoisted(() => ({ react: vi.fn(), purge: vi.fn() }))
const other = vi.hoisted(() => ({ react: vi.fn(), purge: vi.fn() }))
vi.mock('../../src/charts/plotlyBundles', () => ({
  plotlyFor: (data: { type?: string }[]) => Promise.resolve(data.some((trace) => trace.type === 'waterfall') ? other : plotly),
}))

describe('PlotlyFigure', () => {
  beforeEach(() => {
    plotly.react.mockClear()
    plotly.purge.mockClear()
  })

  it('draws the figure the worker returned as it is, keeping its layout', async () => {
    const figure = { data: [{ type: 'bar', x: [1], y: [2] }], layout: { title: { text: 'Daily' } } }
    const { unmount } = render(<PlotlyFigure label="Daily" figure={figure} />)
    await waitFor(() => expect(plotly.react).toHaveBeenCalledOnce())
    const [node, data, layout, config] = plotly.react.mock.calls[0]
    expect(node).toBe(screen.getByRole('img', { name: 'Daily' }))
    expect(data).toBe(figure.data)
    expect(layout).toMatchObject({ title: { text: 'Daily' }, autosize: true })
    expect(config).toMatchObject({ responsive: true, displaylogo: false })
    unmount()
    expect(plotly.purge).toHaveBeenCalledOnce()
  })
})

describe('PlotlyFigure while its figure is read', () => {
  beforeEach(() => {
    plotly.react.mockClear()
    plotly.purge.mockClear()
  })

  it('keeps its box before the figure arrives, then draws into the same box', async () => {
    const { rerender } = render(<PlotlyFigure label="Daily" figure={undefined} />)
    const box = screen.getByRole('img', { name: 'Daily' })
    expect(box).toHaveAttribute('aria-busy', 'true')
    expect(plotly.react).not.toHaveBeenCalled()
    rerender(<PlotlyFigure label="Daily" figure={{ data: [{ type: 'bar' }] }} />)
    await waitFor(() => expect(plotly.react).toHaveBeenCalledOnce())
    expect(plotly.react.mock.calls[0][0]).toBe(box)
    expect(box).not.toHaveAttribute('aria-busy')
  })

  it('draws a changed figure in place, wiping the plot only when it leaves the page', async () => {
    const { rerender, unmount } = render(<PlotlyFigure label="Daily" figure={{ data: [{ type: 'bar', y: [1] }] }} />)
    await waitFor(() => expect(plotly.react).toHaveBeenCalledOnce())
    rerender(<PlotlyFigure label="Daily" figure={{ data: [{ type: 'bar', y: [2] }] }} />)
    await waitFor(() => expect(plotly.react).toHaveBeenCalledTimes(2))
    expect(plotly.purge).not.toHaveBeenCalled()
    unmount()
    expect(plotly.purge).toHaveBeenCalledOnce()
  })
})

describe('PlotlyFigure when its traces need another bundle', () => {
  beforeEach(() => {
    plotly.react.mockClear()
    plotly.purge.mockClear()
    other.react.mockClear()
    other.purge.mockClear()
  })

  it('wipes the plot with the bundle that drew it before the next bundle draws it', async () => {
    const { rerender, unmount } = render(<PlotlyFigure label="Costs" figure={{ data: [{ type: 'bar', y: [1] }] }} />)
    await waitFor(() => expect(plotly.react).toHaveBeenCalledOnce())
    rerender(<PlotlyFigure label="Costs" figure={{ data: [{ type: 'waterfall', y: [1] }] }} />)
    await waitFor(() => expect(other.react).toHaveBeenCalledOnce())
    const box = screen.getByRole('img', { name: 'Costs' })
    expect(plotly.purge).toHaveBeenCalledWith(box)
    expect(plotly.purge.mock.invocationCallOrder[0]).toBeLessThan(other.react.mock.invocationCallOrder[0])
    unmount()
    expect(other.purge).toHaveBeenCalledWith(box)
    expect(plotly.purge).toHaveBeenCalledOnce()
  })
})
