import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { BELOW, trailOf } from '../../../src/pages/shell/crumbs'
import { MENU } from '../../../src/pages/shell/menu'
import { DETAIL } from '../../results/fixtures'
import { runRoutes } from '../../results/serveRun'
import { json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const ENTRIES = new Set(MENU.flatMap((group) => group.items.map((item) => item.to)))

describe('the trail above each page below a list', () => {
  it.each([
    ['/runs/r1', [['Runs', '/runs']]],
    ['/runs/new', [['Runs', '/runs']]],
    ['/sweeps/w1', [['Sweeps', '/sweeps']]],
    ['/sweeps/new', [['Sweeps', '/sweeps']]],
    ['/strategies/s1', [['Strategies', '/strategies']]],
    ['/strategies/s1/v/3', [['Strategies', '/strategies']]],
    ['/strategies/new', [['Strategies', '/strategies']]],
    ['/analyses/an1', [['Analyses', '/analyses']]],
    ['/admin/users/u2', [['Admin', undefined], ['Users', '/admin/users']]],
    ['/admin/costs/plans', [['Admin', undefined], ['Costs and rates', '/admin/costs']]],
    ['/admin/health/', [['Admin', undefined], ['System', '/admin/jobs']]],
  ])('names the parents of %s', (path, trail) => {
    expect(trailOf(path).map((crumb) => [crumb.name, crumb.href])).toEqual(trail)
  })

  it.each(['/', '/runs', '/jobs', '/shared', '/nowhere'])('gives %s, a menu page or none, no trail', (path) => {
    expect(trailOf(path)).toEqual([])
  })

  it('puts every page below a list under a page of the menu', () => {
    expect(BELOW.filter(([, parent]) => !ENTRIES.has(parent))).toEqual([])
  })
})

describe('the breadcrumbs in the top bar', () => {
  it('lead from a run back to the runs', async () => {
    const { router } = renderAt('/runs/r1', runRoutes())
    expect(await screen.findByRole('heading', { level: 1, name: DETAIL.name })).toBeInTheDocument()
    const crumbs = screen.getByRole('navigation', { name: 'Breadcrumb' })
    expect(within(crumbs).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['Runs'])
    await userEvent.click(within(crumbs).getByRole('link', { name: 'Runs' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs'))
    expect(screen.queryByRole('navigation', { name: 'Breadcrumb' })).not.toBeInTheDocument()
  })

  it('name an admin page under Admin and its group, the page its title', async () => {
    renderAt('/admin/costs/plans', { 'GET /api/v1/auth/me': signedIn('admin') })
    expect(await screen.findByRole('heading', { level: 1, name: 'Brokerage plans' })).toBeInTheDocument()
    const crumbs = screen.getByRole('navigation', { name: 'Breadcrumb' })
    expect(within(crumbs).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['Admin', 'Costs and rates'])
    expect(within(crumbs).getByRole('link', { name: 'Costs and rates' })).toHaveAttribute('href', '/admin/costs')
  })

  it("lead from a sweep's analysis back to the analyses", async () => {
    renderAt('/analyses/an1', {
      'GET /api/v1/auth/me': signedIn(),
      'GET /api/v1/analyses/an1': json({
        id: 'an1',
        status: 'queued',
        kind: 'full',
        subject_kind: 'sweep',
        subject_ids: ['w1'],
        adjustment_id: null,
        parameters: {},
        seed: null,
        starts_after_ts: null,
        summary: null,
        figures: [],
        tables: [],
      }),
      'GET /api/v1/sweeps/w1': json({ id: 'w1', status: 'done', strategy: { id: 's1', name: 'straddle', version: 2 } }),
    })
    expect(await screen.findByRole('link', { name: 'straddle, version 2' })).toBeInTheDocument()
    const crumbs = screen.getByRole('navigation', { name: 'Breadcrumb' })
    expect(within(crumbs).getByRole('link', { name: 'Analyses' })).toHaveAttribute('href', '/analyses')
  })
})
