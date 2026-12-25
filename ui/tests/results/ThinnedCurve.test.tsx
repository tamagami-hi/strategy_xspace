import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { chartOf, resetCharts } from '../replay/lightweightCharts'
import { renderAt } from '../support/routed'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const START = Date.parse('2026-10-19T09:15:00+05:30')
const THIN = `GET ${RUN}/equity?adjustment=base`
const WHOLE = `GET ${RUN}/equity?adjustment=base&most_points=all`

function points(count: number) {
  return Array.from({ length: count }, (_, at) => ({ ts: START + at * 60_000, date: '2026-10-19', equity_paise: at * 100 }))
}

function curve(count: number, thinned?: object) {
  return json({ view: 'base', resolution: 'downsampled', points: points(count), ...(thinned && { thinned }) })
}

async function opened(thinned?: object, drawn = 40) {
  const rendered = renderAt('/runs/r1', runRoutes({ [THIN]: curve(drawn, thinned), [WHOLE]: curve(900) }))
  await waitFor(() => expect(chartOf('Equity').data()).toHaveLength(drawn))
  return { ...rendered, card: within(await screen.findByRole('region', { name: 'Profit so far, day by day' })) }
}

function askedWhole(sent: { url?: string; path?: string }[]) {
  return sent.filter((each) => (each.url ?? each.path ?? '').includes('most_points=all')).length
}

describe('a long curve sent thinned (ANA-44)', () => {
  beforeEach(resetCharts)

  it.each([
    [{ points_total: 648_750, steps_per_day: 1 }, 'the first, last, lowest and highest of each trading day'],
    [{ points_total: 648_750, steps_per_day: 20 }, 'the first, last, lowest and highest of each of 20 steps a trading day'],
    [{ points_total: 648_750, days_per_step: 2 }, 'the first, last, lowest and highest of every 2 trading days'],
  ])('says how many of its points are drawn and the finest step, %o', async (thinned, step) => {
    const { card } = await opened(thinned)
    expect(
      card.getByText(`This curve is long, so 40 of 6,48,750 points are drawn: ${step}. Zooming in shows nothing finer.`),
    ).toBeInTheDocument()
  })

  it('draws every point when asked, and then says nothing', async () => {
    const { card, sent } = await opened({ points_total: 900, steps_per_day: 1 })
    expect(askedWhole(sent)).toBe(0)
    await userEvent.click(card.getByRole('button', { name: 'Draw all 900 points' }))
    await waitFor(() => expect(chartOf('Equity').data()).toHaveLength(900))
    expect(card.queryByText(/^This curve is long/)).not.toBeInTheDocument()
  })

  it("asks for every point for the ladder, whose lengths count the curve's own points", async () => {
    const { card } = await opened({ points_total: 900, steps_per_day: 1 })
    await userEvent.click(card.getByRole('button', { name: /^Indicators/ }))
    await userEvent.click(within(card.getByRole('group', { name: 'Indicators shown' })).getByRole('checkbox', { name: 'Fibonacci ladder' }))
    await waitFor(() => expect(chartOf('Equity').line('Fibonacci ladder')?.data()).toHaveLength(900))
    expect(chartOf('Equity').data()).toHaveLength(900)
  })

  it('says nothing of a whole curve and never asks for it again', async () => {
    const { card, sent } = await opened()
    expect(card.queryByText(/^This curve is long/)).not.toBeInTheDocument()
    await userEvent.click(card.getByRole('button', { name: /^Indicators/ }))
    await userEvent.click(within(card.getByRole('group', { name: 'Indicators shown' })).getByRole('checkbox', { name: 'Fibonacci ladder' }))
    await waitFor(() => expect(chartOf('Equity').line('Fibonacci ladder')?.data()).toHaveLength(40))
    expect(askedWhole(sent)).toBe(0)
  })
})
