import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import { DETAIL } from '../../results/fixtures'
import { chart, drawn, resetCharts } from '../../results/plotting'
import { RUN, runRoutes, viewRoutes } from '../../results/serveRun'
import { json } from '../admin/serve'
import { renderAt } from '../../support/routed'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const AT = 1792381801000

describe('the run result', () => {
  beforeEach(resetCharts)

  it('draws the equity with its fills marked and a gap as a break, never a zero', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}/equity?adjustment=base`]: json({
          view: 'base',
          resolution: 'downsampled',
          points: [
            { ts: AT, date: '2026-10-19', equity_paise: 100 },
            { ts: AT + 60_000, date: '2026-10-19', equity_paise: null },
            { ts: AT + 120_000, date: '2026-10-19', equity_paise: 300 },
          ],
        }),
        [`GET ${RUN}/fills?limit=500`]: json({
          view: 'base',
          items: [{ fill_id: 1, ts: AT, date: '2026-10-19', leg: 0, side: 'sell', quantity: 65, reason: 'entry' }],
          next_cursor: null,
          total: 1,
        }),
      }),
    )
    await waitFor(() =>
      expect(chart.series.setData).toHaveBeenCalledWith([
        { time: chartTime(AT), value: 100, color: 'transparent' },
        { time: chartTime(AT + 60_000) },
        { time: chartTime(AT + 120_000), value: 300 },
      ]),
    )
    await waitFor(() =>
      expect(chart.markers.setMarkers).toHaveBeenCalledWith([
        { time: chartTime(AT), position: 'aboveBar', shape: 'arrowDown', color: expect.any(String) },
      ]),
    )
    expect(screen.getByText(/▲ buy, ▼ sell; point at a mark for its fills/)).toBeInTheDocument()
    expect(await screen.findByRole('img', { name: 'Daily P&L' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('tab', { name: 'Risk' }))
    expect(await screen.findByRole('img', { name: 'Underwater' })).toBeInTheDocument()
  })

  it('draws the equity only to where it stops', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}/equity?adjustment=base`]: json({
          view: 'base',
          resolution: 'downsampled',
          points: [
            { ts: AT, date: '2026-10-19', equity_paise: 100 },
            { ts: AT + 86_400_000, date: '2026-10-20', equity_paise: null },
            { ts: AT + 2 * 86_400_000, date: '2026-10-21', equity_paise: null },
          ],
        }),
      }),
    )
    await waitFor(() => expect(chart.series.setData).toHaveBeenLastCalledWith([{ time: chartTime(AT), value: 100 }]))
    expect(await screen.findByText(/^The curve stops on 2026-10-20, the first day with no net P&L/)).toBeInTheDocument()
  })

  it('reads the equity axis in rupees, as every other figure is, from the paise it is drawn in', async () => {
    renderAt('/runs/r1', runRoutes())
    await waitFor(() => expect(chart.made.addSeries).toHaveBeenCalled())
    const [, options] = chart.made.addSeries.mock.calls.at(-1) as unknown as [
      string,
      { priceFormat?: { type: string; formatter: (price: number) => string } },
    ]
    expect(options.priceFormat?.type).toBe('custom')
    expect(options.priceFormat?.formatter(-346903)).toBe('-₹3,469.03')
  })

  it('says when only the first fills are marked', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}/fills?limit=500`]: json({
          view: 'base',
          items: [{ fill_id: 1, ts: AT, date: '2026-10-19', leg: 0, side: 'buy', quantity: 65, reason: 'entry' }],
          next_cursor: 'more',
          total: 1200,
        }),
      }),
    )
    expect(await screen.findByText('Marked from the first 1 of 1,200 fills')).toBeInTheDocument()
  })

  it("puts an adjustment's fills on its days, and leaves a removed day's out", async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}`]: json({ ...DETAIL, current_adjustment_id: 'a1' }),
        ...viewRoutes('a1', 500, 2),
        [`GET ${RUN}/daily?adjustment=a1`]: json({
          view: 'a1',
          days: [
            {
              date: '2026-10-19',
              status: 'traded',
              trades: 1,
              net_pnl_paise: 500,
              kept: true,
              removed_by: null,
              gaps: 0,
            },
            {
              date: '2026-10-20',
              status: 'filtered',
              trades: 0,
              net_pnl_paise: 0,
              kept: false,
              removed_by: 'dte',
              gaps: 0,
            },
          ],
        }),
        [`GET ${RUN}/equity?adjustment=a1`]: json({
          view: 'a1',
          resolution: 'day',
          points: [{ date: '2026-10-19', equity_paise: 500 }],
        }),
        [`GET ${RUN}/fills?limit=500`]: json({
          view: 'a1',
          items: [
            { fill_id: 1, ts: AT, date: '2026-10-19', leg: 1, side: 'buy', quantity: 65, reason: 'entry' },
            {
              fill_id: 2,
              ts: AT + 86_400_000,
              date: '2026-10-20',
              leg: 1,
              side: 'sell',
              quantity: 65,
              reason: 'entry',
            },
          ],
          next_cursor: null,
          total: 2,
        }),
      }),
    )
    const day = Date.parse('2026-10-19T00:00:00+05:30')
    await waitFor(() => expect(chart.series.setData).toHaveBeenCalledWith([{ time: chartTime(day), value: 500 }]))
    await waitFor(() =>
      expect(chart.markers.setMarkers).toHaveBeenCalledWith([
        { time: chartTime(day), position: 'belowBar', shape: 'arrowUp', color: expect.any(String) },
      ]),
    )
  })

  it('draws the calendar heatmap and the return histogram from the daily rows', async () => {
    renderAt('/runs/r1', runRoutes())
    await userEvent.click(await screen.findByRole('tab', { name: 'Performance' }))
    expect(await screen.findByRole('img', { name: 'Calendar of daily P&L' })).toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'Return histogram' })).toBeInTheDocument()
    const types = drawn
      .filter(({ label }) => !label.toLowerCase().includes('slippage'))
      .map(({ figure }) => (figure.data[0] as { type: string }).type)
    expect(new Set(types)).toEqual(new Set(['heatmap', 'histogram']))
  })

  it('shows an equity with no fills, and no histogram before the daily rows', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({ [`GET ${RUN}/daily?adjustment=base`]: json({ error: { code: 'internal', message: 'no' } }, 500) }),
    )
    expect(await screen.findByRole('img', { name: 'Equity' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('tab', { name: 'Performance' }))
    await screen.findByRole('region', { name: 'Returns' })
    expect(screen.queryByRole('img', { name: 'Return histogram' })).not.toBeInTheDocument()
  })
})
