import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { CATALOGUE } from '../builder/catalogue'
import { DETAIL } from '../results/fixtures'
import { RUN, runRoutes } from '../results/serveRun'
import { type Route, json } from './admin/serve'
import { renderAt, signedIn } from '../support/routed'
import { openPart } from '../results/tabs'

vi.mock('lightweight-charts', async () => (await import('../results/plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('../results/plotting')).fakeFigure())

function setupRoutes() {
  const spec = {
    underlying: { type: 'index', name: 'NIFTY' },
    strategy_type: { type: 'intraday' },
    legs: [],
    filters: { dte: null, weekdays: null, vix: null, regimes: null, excluded_dates: null },
    slippage: { pct_of_premium: null },
  }
  return {
    STRATEGY: {
      'GET /api/v1/strategies/s1': json({
        id: 's1',
        name: 'the straddle',
        latest_version: 1,
        versions: [{ version: 1, created_ts: 0 }],
      }),
      'GET /api/v1/strategies/s1/versions/1': json({ version: 1, spec }),
    },
    RANGE_ROUTE: { 'GET /api/v1/market/underlyings': json(CATALOGUE) },
  }
}

const FAILED: Route = json({ error: { code: 'internal', message: 'the server failed' } }, 500)

function alerts() {
  return screen.getAllByRole('alert').map((each) => each.textContent)
}

describe('a run result whose read fails says so', () => {
  it.each([
    ['metrics', `GET ${RUN}/metrics?adjustment=base`, 'The metrics could not be read: the server failed'],
    ['days', `GET ${RUN}/daily?adjustment=base`, 'The days could not be read: the server failed'],
    ['equity', `GET ${RUN}/equity?adjustment=base`, 'The equity curve could not be read: the server failed'],
    ['fills', `GET ${RUN}/fills?limit=500`, 'The fills could not be read: the server failed'],
    ['adjustments', `GET ${RUN}/adjustments`, 'The adjustments could not be read: the server failed'],
  ])('%s', async (_, route, text) => {
    renderAt('/runs/r1', runRoutes({ [route]: FAILED }))
    await waitFor(() => expect(alerts()).toContain(text))
  })

  it('says the trades could not be read on their tab', async () => {
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/positions?adjustment=base&limit=500`]: FAILED }))
    await userEvent.click(await screen.findByRole('tab', { name: 'Trades' }))
    const region = await screen.findByRole('region', { name: 'Trades' })
    expect(await within(region).findByRole('alert')).toHaveTextContent('the server failed')
  })

  it('draws no empty equity chart that could read as no trades', async () => {
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/equity?adjustment=base`]: FAILED }))
    await screen.findByText(/The equity curve could not be read/)
    expect(screen.queryByRole('img', { name: 'Equity' })).not.toBeInTheDocument()
    expect(screen.queryByRole('img', { name: 'Underwater' })).not.toBeInTheDocument()
  })

  it('names what failed on a grantee too', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        'GET /api/v1/auth/me': signedIn('user'),
        [`GET ${RUN}`]: json({ ...DETAIL, shared_by: 'ben' }),
        [`GET ${RUN}/metrics?adjustment=base`]: FAILED,
      }),
    )
    await waitFor(() => expect(alerts()).toContain('The metrics could not be read: the server failed'))
  })
})

describe('the Days tab, when the trades cannot be read', () => {
  it('says so, and opens no replay without an underlying', async () => {
    const { router } = renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/positions?adjustment=base&limit=500`]: FAILED, [`GET ${RUN}/trades?adjustment=base&limit=20`]: FAILED }))
    await openPart('Days')
    const region = await screen.findByRole('region', { name: 'Days' })
    expect(await within(region).findByRole('alert')).toHaveTextContent(
      'The underlying could not be read: the server failed',
    )
    await userEvent.click(within(region).getByRole('cell', { name: '2026-10-19' }))
    expect(router.state.location.pathname).toBe('/runs/r1')
  })
})

describe('an analysis whose read fails', () => {
  it('shows the failure on the run, not a promise of a report', async () => {
    const listed = [{ analysis_id: 'an1', adjustment_id: null, kind: 'full', status: 'done' }]
    renderAt(
      '/runs/r1',
      runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, analyses: listed }), 'GET /api/v1/analyses/an1': FAILED }),
    )
    await userEvent.click(await screen.findByRole('tab', { name: 'All figures' }))
    const region = await screen.findByRole('region', { name: 'Analyses' })
    expect(await within(region).findByRole('alert')).toHaveTextContent(
      'The analysis could not be read: the server failed',
    )
  })

  it('shows the failure, and does not call it "not served yet"', async () => {
    renderAt('/analyses/a1', { 'GET /api/v1/analyses/a1': FAILED })
    expect(await screen.findByRole('alert')).toHaveTextContent('the server failed')
    expect(screen.queryByText(/not served yet/)).not.toBeInTheDocument()
  })
})

describe('a breakdown whose read fails', () => {
  it('shows the failure, not "not served yet"', async () => {
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: FAILED }))
    await userEvent.click(await screen.findByRole('tab', { name: 'When it works' }))
    const region = await screen.findByRole('region', { name: 'When it works' })
    expect(await within(region).findByRole('alert')).toHaveTextContent('the server failed')
    expect(within(region).queryByText(/not served yet/)).not.toBeInTheDocument()
  })
})

describe('run setup', () => {
  it('says the plans could not be read, rather than offering only none', async () => {
    const { STRATEGY, RANGE_ROUTE } = setupRoutes()
    renderAt('/runs/new?strategy=s1&version=1', { ...STRATEGY, ...RANGE_ROUTE, 'GET /api/v1/brokerage-plans': FAILED })
    await waitFor(() => expect(alerts()).toContain('The brokerage plans could not be read: the server failed'))
  })
})

describe('the admin lists', () => {
  it.each([
    ['/admin/holidays', 'GET /api/v1/admin/holidays', 'The holidays could not be read: the server failed'],
    ['/admin/holidays', 'GET /api/v1/admin/weekend-sessions', 'The full weekend sessions could not be read: the server failed'],
    ['/admin/rates', 'GET /api/v1/admin/risk-free-rates', 'The rates could not be read: the server failed'],
  ])('%s', async (path, route, text) => {
    renderAt(path, { [route]: FAILED })
    await waitFor(() => expect(alerts()).toContain(text))
  })
})

describe('compare', () => {
  it('says which run could not be read', async () => {
    renderAt('/compare?runs=r1,r2', {
      [`GET ${RUN}`]: FAILED,
      'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2' }),
      'GET /api/v1/runs/r1/adjustments': json({ current_adjustment_id: null, items: [] }),
      'GET /api/v1/runs/r2/adjustments': json({ current_adjustment_id: null, items: [] }),
      'GET /api/v1/runs?limit=500': json({ items: [{ ...DETAIL, name: 'the straddle' }], next_cursor: null, total: 1 }),
    })
    await waitFor(() => expect(alerts()).toContain('the straddle could not be read: the server failed'))
    expect(alerts().join(' ')).not.toContain('r1')
  })
})
