import { screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { straddle, toDocument } from '../../src/builder/draft'
import { CATALOGUE } from '../builder/catalogue'
import { json, me } from '../pages/admin/serve'
import { PATH as SWEEP_PATH, routes as sweepRoutes } from '../pages/sweeps/sweepRoutes'
import { renderAt, signedIn } from '../support/routed'
import { DETAIL } from './fixtures'
import { ME, RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())
vi.mock('../../src/charts/plotlyBundles', () => ({
  plotlyFor: () => Promise.resolve({ react: vi.fn(), purge: vi.fn() }),
  preloadPlotly: () => Promise.resolve(),
}))

const READ_ONLY = /^Read only:/
const NOT_FOUND = json({ error: { code: 'not_found', message: 'not found' } }, 404)
const STRATEGY = '/api/v1/strategies/s1'
const STRATEGY_DETAIL = {
  id: 's1',
  name: 'the straddle',
  description: null,
  latest_version: 1,
  archived: false,
  created_ts: 0,
  updated_ts: 0,
  versions: [{ version: 1, created_ts: Date.UTC(2026, 9, 1) }],
  copied_from: null,
  owner_username: 'ben',
}

function strategyRoutes(owner: string) {
  return {
    'GET /api/v1/market/underlyings': json(CATALOGUE),
    'GET /api/v1/strategies?archived=true&limit=500': json({ items: [], next_cursor: null, total: 0 }),
    [`GET ${STRATEGY}`]: json({ ...STRATEGY_DETAIL, owner_username: owner }),
    [`GET ${STRATEGY}/versions/1`]: json({
      version: 1,
      spec: { ...toDocument(straddle()), name: 'the straddle' },
      schema_version: 1,
      created_ts: 0,
    }),
    [`GET ${STRATEGY}/holdout`]: NOT_FOUND,
  }
}

describe('UI-5: a run, sweep or strategy the viewer can only read says so in its header', () => {
  it('names who shared a run with the viewer', async () => {
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, shared_by: 'ben' }) }))
    expect(await screen.findByText('Read only: shared by ben')).toBeInTheDocument()
  })

  it("names the owner of another user's run to the admin", async () => {
    renderAt('/runs/r1', runRoutes({ [ME]: me(), [`GET ${RUN}/shares`]: NOT_FOUND }))
    expect(await screen.findByText("Read only: ann's")).toBeInTheDocument()
  })

  it('says nothing of the kind on the viewer’s own run', async () => {
    renderAt('/runs/r1', runRoutes())
    await screen.findByRole('group', { name: 'Net profit' })
    expect(screen.queryByText(READ_ONLY)).not.toBeInTheDocument()
  })

  it("names the owner of another user's sweep to the admin", async () => {
    renderAt(SWEEP_PATH, sweepRoutes({ owner: { username: 'ben' } }))
    expect(await screen.findByText("Read only: ben's")).toBeInTheDocument()
  })

  it("says nothing on the admin's own sweep, nor on a user's own", async () => {
    const first = renderAt(SWEEP_PATH, sweepRoutes({ owner: { username: 'admin' } }))
    await screen.findByRole('heading', { name: 'Sweep of straddle, version 2' })
    expect(screen.queryByText(READ_ONLY)).not.toBeInTheDocument()
    first.view.unmount()
    renderAt(SWEEP_PATH, { 'GET /api/v1/auth/me': signedIn('user'), ...sweepRoutes({ owner: { username: 'ann' } }) })
    await screen.findByRole('heading', { name: 'Sweep of straddle, version 2' })
    expect(screen.queryByText(READ_ONLY)).not.toBeInTheDocument()
  })

  it("names the owner of another user's strategy to the admin", async () => {
    renderAt('/strategies/s1', strategyRoutes('ben'))
    expect(await screen.findByText("Read only: ben's")).toBeInTheDocument()
  })

  it("says nothing on the admin's own strategy", async () => {
    renderAt('/strategies/s1', strategyRoutes('admin'))
    expect(await screen.findByRole('link', { name: 'Set up a run' })).toBeInTheDocument()
    expect(screen.queryByText(READ_ONLY)).not.toBeInTheDocument()
  })
})
