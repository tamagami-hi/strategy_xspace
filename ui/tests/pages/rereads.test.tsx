import type { QueryClient } from '@tanstack/react-query'
import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { metrics } from '../results/fixtures'
import { resetCharts } from '../results/plotting'
import { RUN, runRoutes, tradesPage } from '../results/serveRun'
import { type Route, json } from './admin/serve'
import { JOBS_PATH, RUNS_PATH, SHARED_PATH, STRATEGIES_PATH, job, page, run, shared } from './runs/fixtures'
import { renderAt } from '../support/routed'

vi.mock('lightweight-charts', async () => (await import('../results/plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('../results/plotting')).fakeFigure())

const FAILED: Route = json({ error: { code: 'internal', message: 'the server failed' } }, 500)
const SWEEPS = 'GET /api/v1/sweeps?limit=500'
const STRATEGY = { id: 's1', name: 'the straddle', latest_version: 2, updated_ts: 0, runs: 3 }
const SWEEP = {
  id: 'w1',
  kind: 'grid',
  search: 'grid',
  status: 'done',
  objective: 'net_pnl',
  strategy: { id: 's1', name: 'straddle', version: 2 },
  parameters: { sl: [20, 30] },
  trials_total: 4,
  trials_done: 4,
  lifetime_trials: 4,
  best_trial: null,
  analysis_id: null,
  run_fields: { name: 'the sweep w1', date_from: '2026-10-19', date_to: '2026-10-28' },
}
const BUCKET = {
  key: '0',
  trades: 12,
  win_rate: 0.75,
  net_pnl_paise: 346903,
  avg_win_paise: 84225,
  avg_loss_paise: -276231,
  max_profit_paise: 173486,
  max_loss_paise: -761896,
}

function switchable(good: Route) {
  let failing = false
  const route: Route = (body) => (failing ? FAILED(body) : good(body))
  return { route, fail: (on: boolean) => (failing = on) }
}

function againText(what: string) {
  return `${what} could not be read again (the server failed); this is as it was last read.`
}

async function readAgain(client: QueryClient) {
  await act(() => client.refetchQueries({ type: 'active' }))
}

async function failsThenMends(client: QueryClient, read: ReturnType<typeof switchable>, what: string, shown: () => HTMLElement) {
  read.fail(true)
  await readAgain(client)
  expect(await screen.findByText(againText(what))).toHaveAttribute('role', 'status')
  expect(shown()).toBeInTheDocument()
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  read.fail(false)
  await readAgain(client)
  await waitFor(() => expect(screen.queryByText(againText(what))).not.toBeInTheDocument())
  expect(shown()).toBeInTheDocument()
}

describe('a page whose re-read fails keeps what it showed, under a one-line notice', () => {
  beforeEach(resetCharts)

  it.each([
    ['/runs', RUNS_PATH, page([run('r1')]), 'The runs', 'run r1'],
    ['/sweeps', SWEEPS, page([SWEEP]), 'The sweeps', 'the sweep w1'],
    ['/strategies', STRATEGIES_PATH, page([STRATEGY]), 'The strategies', 'the straddle'],
    ['/jobs', JOBS_PATH, page([job('7', { kind: 'market_read', target: {} })]), 'The jobs', 'Market read'],
    ['/shared', SHARED_PATH, page([shared('h1')]), 'The shared runs', 'shared h1'],
  ])('the list at %s', async (path, key, reply, what, row) => {
    const read = switchable(json(reply))
    const { client } = renderAt(path, { [key]: read.route })
    const shown = () => screen.getByText(row, { selector: 'td, td *' })
    await waitFor(() => expect(shown()).toBeInTheDocument())
    await failsThenMends(client, read, what, shown)
  })

  it('the overview, each card under its own notice', async () => {
    const read = switchable(json(page([run('r1')])))
    const { client } = renderAt('/', {
      [JOBS_PATH]: json(page([])),
      [RUNS_PATH]: read.route,
      [SHARED_PATH]: json(page([])),
      [STRATEGIES_PATH]: json(page([])),
    })
    const latest = () => screen.getByRole('region', { name: 'Latest results' })
    await waitFor(() => expect(within(latest()).getByText('run r1')).toBeInTheDocument())
    await failsThenMends(client, read, 'The runs', () => within(latest()).getByText('run r1'))
  })

  it("the run's numbers, its days and its breakdown", async () => {
    const numbers = switchable(json({ view: 'base', metrics: metrics(-346903, 13) }))
    const rows = switchable(json({ by: 'dte', rows: [BUCKET] }))
    const { client } = renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}/metrics?adjustment=base`]: numbers.route,
        [`GET ${RUN}/breakdown?adjustment=base&by=dte`]: rows.route,
      }),
    )
    const net = () => within(screen.getByRole('group', { name: 'Net P&L' })).getByText('-₹3,469.03')
    await waitFor(() => expect(net()).toBeInTheDocument())
    await failsThenMends(client, numbers, 'The metrics', net)
    await userEvent.click(screen.getByRole('tab', { name: 'Breakdowns' }))
    const table = () => screen.getByRole('table', { name: 'By DTE' })
    await waitFor(() => expect(table()).toBeInTheDocument())
    await failsThenMends(client, rows, 'The breakdown', table)
  })

  it("the run's trades", async () => {
    const read = switchable(tradesPage('base', -346903))
    const { client } = renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/trades?adjustment=base&limit=500`]: read.route }))
    await userEvent.click(await screen.findByRole('tab', { name: 'Trades' }))
    const region = await screen.findByRole('region', { name: 'Trades' })
    const shown = () => within(region).getByText('All 1 trade of this view')
    await waitFor(() => expect(shown()).toBeInTheDocument())
    await failsThenMends(client, read, 'The trades', shown)
  })
})
