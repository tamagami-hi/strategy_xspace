import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { resetCharts } from '../../results/plotting'
import { metrics } from '../../results/fixtures'
import { RUN, runRoutes, tradesPage, viewRoutes } from '../../results/serveRun'
import { json } from '../admin/serve'
import { RUNS_PATH, page, run } from '../runs/fixtures'
import { renderAt } from '../../support/routed'
import { openPart, openTab } from '../../results/tabs'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

type Routed = { state: { location: { pathname: string } } }

function menuLink(name: string) {
  return within(screen.getByRole('navigation', { name: 'Pages' })).getByRole('link', { name })
}

async function via(name: string, router: Routed, path: string) {
  await userEvent.click(menuLink(name))
  await waitFor(() => expect(router.state.location.pathname).toBe(path))
}

const SLIPPED = {
  slippage_pct_ppb: 15000000,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}
const ADJUSTED = 'An adjustment: slippage 1.5%; no VIX rule; every DTE; every weekday'
const RECORDED = /Recorded one more trial/

function adjustedRoutes() {
  let made = false
  const row = { adjustment_id: 'a1', settings: SLIPPED, created_ts: 0, created_by: 'ann', metrics: metrics(-1041001, 7) }
  return runRoutes({
    ...viewRoutes('a1', -1041001, 7),
    [`GET ${RUN}/adjustments`]: () => Response.json({ current_adjustment_id: made ? 'a1' : null, items: made ? [row] : [] }),
    [`POST ${RUN}/adjustments`]: () => {
      made = true
      const applied = { adjustment_id: 'a1', settings: SLIPPED, metrics: { ...metrics(-1041001, 7), family_trials: 6 }, trial_recorded: true }
      return Response.json(applied, { status: 201 })
    },
  })
}

describe('a result or a list keeps what was left on it across navigation', () => {
  beforeEach(resetCharts)

  it("keeps a run result's tab and its trade filters", async () => {
    const { router } = renderAt(
      '/runs/r1',
      runRoutes({ [`GET ${RUN}/trades?adjustment=base&result=win&limit=500`]: tradesPage('base', 0) }),
    )
    await userEvent.click(await screen.findByRole('tab', { name: 'Trades' }))
    const region = await screen.findByRole('region', { name: 'Trades' })
    await userEvent.click(within(region).getByRole('button', { name: 'Filter' }))
    await userEvent.selectOptions(within(region).getByLabelText('Win or loss'), 'win')
    await via('Runs', router, '/runs')
    await act(() => router.navigate({ to: '/runs/$id', params: { id: 'r1' } }))
    expect(await screen.findByRole('tab', { name: 'Trades', selected: true })).toBeInTheDocument()
    const back = await screen.findByRole('region', { name: 'Trades' })
    expect(within(back).getByRole('group', { name: 'Filters set' })).toHaveTextContent('Win or loss win')
    expect(within(back).getByLabelText('Win or loss')).toHaveValue('win')
  })

  it("keeps the view and tab chosen, not the one-time answer to an Apply", async () => {
    const { router } = renderAt('/runs/r1', adjustedRoutes())
    await userEvent.click(await screen.findByRole('button', { name: 'Adjust' }))
    await userEvent.type(await screen.findByLabelText('Slippage %'), '1.5')
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    expect(await screen.findByText(ADJUSTED)).toBeInTheDocument()
    expect(screen.getByText(RECORDED)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('tab', { name: 'All figures' }))
    await waitFor(() => expect(screen.getByRole('row', { name: /^Versions of the strategy tried/ })).not.toHaveTextContent('at least'))
    await via('Runs', router, '/runs')
    await act(() => router.navigate({ to: '/runs/$id', params: { id: 'r1' } }))
    expect(await screen.findByText(ADJUSTED)).toBeInTheDocument()
    expect(screen.getByRole('tab', { name: 'All figures', selected: true })).toBeInTheDocument()
    expect(screen.queryByText(RECORDED)).not.toBeInTheDocument()
    expect(await screen.findByRole('row', { name: /^Versions of the strategy tried/ })).toHaveTextContent('at least 2')
  })

  it("keeps a run's breakdown and its event filters", async () => {
    const { router } = renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({ by: 'dte', rows: [] }),
        [`GET ${RUN}/breakdown?adjustment=base&by=weekday&count=positions`]: json({ by: 'weekday', rows: [] }),
        [`GET ${RUN}/events?limit=500`]: json(page([])),
        [`GET ${RUN}/events?date=2026-10-20&limit=500`]: json(page([])),
      }),
    )
    await openTab('When it works')
    await userEvent.click(await screen.findByRole('button', { name: 'Weekday' }))
    await openPart('Events')
    await userEvent.type(await screen.findByLabelText('Day'), '2026-10-20')
    await via('Runs', router, '/runs')
    await act(() => router.navigate({ to: '/runs/$id', params: { id: 'r1' } }))
    expect(await screen.findByLabelText('Day')).toHaveValue('2026-10-20')
    await openTab('When it works')
    expect(await screen.findByRole('button', { name: 'Weekday' })).toHaveAttribute('aria-pressed', 'true')
  })

  it("keeps a list's search and its chips", async () => {
    const { router } = renderAt('/runs', { [RUNS_PATH]: json(page([run('r1'), run('r2')])) })
    await screen.findByRole('link', { name: 'run r2' })
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search runs' }), 'r1')
    await userEvent.click(within(screen.getByRole('group', { name: 'Filters' })).getByRole('button', { name: 'Finished' }))
    await via('Jobs', router, '/jobs')
    await via('Runs', router, '/runs')
    expect(await screen.findByRole('searchbox', { name: 'Search runs' })).toHaveValue('r1')
    expect(screen.getByRole('button', { name: 'Finished' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.queryByRole('link', { name: 'run r2' })).not.toBeInTheDocument()
  })

  it('keeps the runs ticked to compare, and drops one removed meanwhile', async () => {
    let listed = [run('r1'), run('r2'), run('r3')]
    const { router } = renderAt('/runs', { [RUNS_PATH]: () => Response.json(page(listed)) })
    await userEvent.click(await screen.findByRole('checkbox', { name: 'Compare run r1' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Compare run r2' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Compare run r3' }))
    expect(screen.getByRole('link', { name: 'Compare 3 runs' })).toBeInTheDocument()
    await via('Jobs', router, '/jobs')
    listed = [run('r1'), run('r3')]
    await via('Runs', router, '/runs')
    await waitFor(() => expect(screen.queryByRole('link', { name: 'run r2' })).not.toBeInTheDocument())
    const link = await screen.findByRole('link', { name: 'Compare 2 runs' })
    expect(new URL(link.getAttribute('href') ?? '', 'http://x').searchParams.get('runs')).toBe('r1,r3')
    expect(screen.getByRole('checkbox', { name: 'Compare run r1' })).toBeChecked()
  })

  it('sends the side menu back to the address a page was last at', async () => {
    const { router } = renderAt('/compare?runs=r1,r2', {})
    await screen.findByRole('group', { name: 'The runs compared' })
    await via('Jobs', router, '/jobs')
    const href = menuLink('Compare').getAttribute('href') ?? ''
    expect(new URL(href, 'http://x').searchParams.get('runs')).toBe('r1,r2')
    await via('Compare', router, '/compare')
    expect(router.state.location.search).toEqual({ runs: 'r1,r2' })
  })
})
