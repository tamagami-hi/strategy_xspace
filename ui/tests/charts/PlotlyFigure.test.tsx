import { act, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { PlotlyFigure } from '../../src/charts/PlotlyFigure'
import { TOKEN_VALUES, chartColour, chooseTheme, themeSheet } from './themeSheet'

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

  it("draws the figure the worker returned as it is, keeping its layout but the title its card gives", async () => {
    const figure = {
      data: [{ type: 'bar', x: [1], y: [2] }],
      layout: { title: { text: 'Daily' }, xaxis: { title: { text: 'session' } } },
    }
    const { unmount } = render(<PlotlyFigure label="Daily" figure={figure} />)
    await waitFor(() => expect(plotly.react).toHaveBeenCalledOnce())
    const [node, data, layout, config] = plotly.react.mock.calls[0]
    expect(node).toBe(screen.getByRole('img', { name: 'Daily' }))
    expect(data).toBe(figure.data)
    expect(layout).toMatchObject({ xaxis: { title: { text: 'session' } }, autosize: true })
    expect(layout).not.toHaveProperty('title')
    expect(config).toMatchObject({ responsive: true, displaylogo: false })
    unmount()
    expect(plotly.purge).toHaveBeenCalledOnce()
  })
})

describe('PlotlyFigure with days for labels', () => {
  beforeEach(() => plotly.react.mockClear())

  it('draws them in their order, whichever line is drawn first', async () => {
    const line = (x: string[]) => ({ type: 'scatter', x, y: x.map(() => 1) })
    const figure = { data: [line(['2026-09-29']), line(['2026-09-01', '2026-09-29'])], layout: { xaxis: { type: 'category' } } }
    render(<PlotlyFigure label="Is it still working?" figure={figure} />)
    await waitFor(() => expect(plotly.react).toHaveBeenCalledOnce())
    expect(plotly.react.mock.calls[0][2]).toMatchObject({ xaxis: { type: 'category', categoryorder: 'category ascending' } })
  })
})

describe("PlotlyFigure's note", () => {
  it("says a figure's own subtitle under it, where its words wrap, so dropping the title loses no reading", async () => {
    const title = { text: 'PBO', subtitle: { text: 'unpurged: this strategy carries positions' } }
    render(<PlotlyFigure label="PBO" figure={{ data: [], layout: { title } }} />)
    expect(await screen.findByText('unpurged: this strategy carries positions')).toBeInTheDocument()
    expect(screen.queryByText('PBO')).not.toBeInTheDocument()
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

describe('PlotlyFigure on a theme switch', () => {
  let removeSheet: () => void

  beforeEach(() => {
    plotly.react.mockClear()
    removeSheet = themeSheet()
    chooseTheme('light')
  })

  afterEach(() => {
    removeSheet()
    chooseTheme(null)
  })

  it("lays the theme over a worker's figure and draws it again in the other theme, its words and values kept", async () => {
    const figure = {
      data: [{ type: 'scatter', name: 'median', x: [1, 2], y: [3, 4], line: { color: '#1f77b4' } }],
      layout: { template: {}, title: { text: 'Bootstrap fan' }, yaxis: { title: { text: '₹' } } },
    }
    render(<PlotlyFigure label="Bootstrap fan" figure={figure} />)
    await waitFor(() => expect(plotly.react).toHaveBeenCalledOnce())
    const drawnIn = (call: number) => {
      const [, data, layout] = plotly.react.mock.calls[call]
      return { trace: data[0], layout, template: layout.template.layout }
    }
    const light = drawnIn(0)
    expect(light.trace).toMatchObject({ name: 'median', x: [1, 2], y: [3, 4], line: { color: chartColour('--chart-series-1', 'light') } })
    expect(light.template.colorway[0]).toBe(chartColour('--chart-series-1', 'light'))
    expect(light.template.xaxis.tickfont.family).toBe(TOKEN_VALUES.light['--font-mono'])
    expect(light.layout).toMatchObject({ yaxis: { title: { text: '₹' } } })
    act(() => chooseTheme('dark'))
    await waitFor(() => expect(plotly.react).toHaveBeenCalledTimes(2))
    const dark = drawnIn(1)
    expect(dark.trace.line.color).toBe(chartColour('--chart-series-1', 'dark'))
    expect(dark.template.colorway).toEqual(Array.from({ length: 8 }, (_, at) => chartColour(`--chart-series-${at + 1}`, 'dark')))
    expect(dark.layout).toMatchObject({ yaxis: { title: { text: '₹' } } })
    expect(figure.data[0].line.color).toBe('#1f77b4')
  })
})
