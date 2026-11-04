import { render, screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { PlotlyFigure } from '../../src/charts/PlotlyFigure'

const plotly = vi.hoisted(() => ({ react: vi.fn(), purge: vi.fn() }))
vi.mock('plotly.js-dist-min', () => ({ default: plotly }))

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
