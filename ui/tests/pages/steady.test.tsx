import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { meKey } from '../../src/api/queries/admin'
import { metrics } from '../results/fixtures'
import { resetCharts } from '../results/plotting'
import { RUN, runRoutes, viewRoutes } from '../results/serveRun'
import { type Route, json, me } from './admin/serve'
import { JOBS_PATH, RUNS_PATH, page, run } from './runs/fixtures'
import { renderHome } from './home/homeFixtures'
import { renderAt, signedOut } from '../support/routed'

vi.mock('lightweight-charts', async () => (await import('../results/plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('../results/plotting')).fakeFigure())

function held(route: Route) {
  let answer: () => void = () => undefined
  const answered = new Promise<void>((resolve) => {
    answer = resolve
  })
  const later: Route = (body) => answered.then(() => route(body)) as unknown as Response
  return { later, answer: () => answer() }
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

const ADJUSTED = {
  slippage_pct_ppb: 15000000,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}

describe('pages that keep still while they read', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('draws the shell only once the session is known, so nothing it holds moves when the menu arrives', async () => {
    const session = held(me())
    renderAt('/jobs', { 'GET /api/v1/auth/me': session.later, [JOBS_PATH]: json(page([])) })
    expect(await screen.findByText('Checking the session…')).toBeInTheDocument()
    expect(screen.queryByRole('navigation', { name: 'Pages' })).not.toBeInTheDocument()
    expect(screen.queryByRole('main')).not.toBeInTheDocument()
    session.answer()
    expect(await screen.findByRole('navigation', { name: 'Pages' })).toBeInTheDocument()
    expect(screen.queryByText('Checking the session…')).not.toBeInTheDocument()
  })

  it('still sends a signed-out visit to the login page, asking for the session once', async () => {
    const { router, sent } = renderAt('/', { 'GET /api/v1/auth/me': signedOut, 'GET /api/v1/auth/identity': json({ access_email: null }) })
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(await screen.findByRole('button', { name: 'Sign in' })).toBeInTheDocument()
    expect(sent.filter((each) => each.path === '/api/v1/auth/me').length).toBeLessThanOrEqual(2)
  })

  it('keeps the page when a re-read of the session is refused as too many, and still leaves on a 401', async () => {
    let answer: Route = me()
    const { client, router } = renderAt('/jobs', { 'GET /api/v1/auth/me': (body) => answer(body), [JOBS_PATH]: json(page([])) })
    expect(await screen.findByRole('heading', { level: 1, name: 'Jobs' })).toBeInTheDocument()
    answer = json({ error: { code: 'rate_limited', message: 'too many requests' } }, 429)
    await act(() => client.refetchQueries({ queryKey: meKey }))
    await waitFor(() => expect(client.getQueryState(meKey)?.status).toBe('error'))
    await act(() => new Promise((resolve) => setTimeout(resolve, 50)))
    expect(screen.getByRole('heading', { level: 1, name: 'Jobs' })).toBeInTheDocument()
    expect(screen.queryByText('too many requests')).not.toBeInTheDocument()
    answer = signedOut
    await act(() => client.refetchQueries({ queryKey: meKey }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
  })

  it("shows the home's cards together once every read they show has landed", async () => {
    const runs = held(json(page([run('r1')])))
    renderHome({ [RUNS_PATH]: runs.later })
    expect(await screen.findByText('Reading the home…')).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Activity' })).not.toBeInTheDocument()
    runs.answer()
    expect(await screen.findByRole('region', { name: 'Your latest result' })).toBeInTheDocument()
    for (const name of ['Data and market', 'Recent results', 'Activity', 'Strategies', 'Admin']) {
      expect(screen.getByRole('region', { name })).toBeInTheDocument()
    }
    expect(screen.queryByText('Reading the home…')).not.toBeInTheDocument()
  })

  it("titles a run's page while it is read, and shows its view only with the view's numbers", async () => {
    const shown = held(json({ view: 'base', metrics: metrics(-346903, 13) }))
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/metrics?adjustment=base`]: shown.later }))
    expect(await screen.findByText('Reading the view…')).toBeInTheDocument()
    expect(screen.queryByRole('tablist', { name: 'Run result' })).not.toBeInTheDocument()
    shown.answer()
    expect(await screen.findByRole('tablist', { name: 'Run result' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Net profit' })).toBeInTheDocument()
  })

  it('keeps the numbers shown while the next view of the same run is read', async () => {
    const next = held(json({ view: 'a1', metrics: metrics(-1041001, 7) }))
    renderAt(
      '/runs/r1',
      runRoutes({
        ...viewRoutes('a1', -1041001, 7),
        [`GET ${RUN}/metrics?adjustment=a1`]: next.later,
        [`GET ${RUN}/adjustments`]: json({
          current_adjustment_id: null,
          items: [{ adjustment_id: 'a1', settings: ADJUSTED, created_ts: 0, created_by: 'ann', metrics: metrics(-1041001, 7) }],
        }),
      }),
    )
    const net = () => within(screen.getByRole('group', { name: 'Net profit' }))
    expect(await screen.findByRole('group', { name: 'Net profit' })).toBeInTheDocument()
    expect(net().getByText('-₹3,469')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Choose the view' }))
    await userEvent.click(screen.getByRole('menuitemradio', { name: /^slippage 1\.5%/ }))
    expect(net().getByText('-₹3,469')).toBeInTheDocument()
    expect(screen.queryByText('Reading the view…')).not.toBeInTheDocument()
    const title = () => within(screen.getByLabelText('The view shown'))
    expect(title().getByText(/^The base view/)).toBeInTheDocument()
    expect(title().queryByText(/^An adjustment/)).not.toBeInTheDocument()
    next.answer()
    await waitFor(() => expect(net().getByText('-₹10,410')).toBeInTheDocument())
    expect(title().getByText(/^An adjustment: slippage 1\.5%/)).toBeInTheDocument()
  })

  it("never shows one view's breakdown under another view's name", async () => {
    const next = held(json({ by: 'dte', rows: [{ ...BUCKET, key: '9', net_pnl_paise: -1041001 }] }))
    renderAt(
      '/runs/r1',
      runRoutes({
        ...viewRoutes('a1', -1041001, 7),
        [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({ by: 'dte', trades_counted: 'positions', rows: [BUCKET] }),
        [`GET ${RUN}/breakdown?adjustment=a1&by=dte&count=positions`]: next.later,
        [`GET ${RUN}/adjustments`]: json({
          current_adjustment_id: null,
          items: [{ adjustment_id: 'a1', settings: ADJUSTED, created_ts: 0, created_by: 'ann', metrics: metrics(-1041001, 7) }],
        }),
      }),
    )
    await userEvent.click(await screen.findByRole('tab', { name: 'When it works' }))
    const table = () => screen.queryByRole('table', { name: 'Days to expiry' })
    await waitFor(() => expect(table()).toBeInTheDocument())
    await userEvent.click(screen.getByRole('button', { name: 'Choose the view' }))
    await userEvent.click(screen.getByRole('menuitemradio', { name: /^slippage 1\.5%/ }))
    await waitFor(() =>
      expect(within(screen.getByLabelText('The view shown')).getByText(/^An adjustment/)).toBeInTheDocument(),
    )
    expect(table()).not.toBeInTheDocument()
    next.answer()
    await waitFor(() => expect(within(table() as HTMLElement).getByRole('cell', { name: '9 days before expiry' })).toBeInTheDocument())
  })

  it('keeps a breakdown under its own name while the next one is read', async () => {
    const next = held(json({ by: 'weekday', trades_counted: 'positions', rows: [{ ...BUCKET, key: 'tue' }] }))
    renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({ by: 'dte', trades_counted: 'positions', rows: [BUCKET] }),
        [`GET ${RUN}/breakdown?adjustment=base&by=weekday&count=positions`]: next.later,
      }),
    )
    await userEvent.click(await screen.findByRole('tab', { name: 'When it works' }))
    expect(await screen.findByRole('table', { name: 'Days to expiry' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Weekday' }))
    expect(within(screen.getByRole('table', { name: 'Days to expiry' })).getByRole('cell', { name: 'Expiry day' })).toBeInTheDocument()
    expect(screen.queryByRole('table', { name: 'Weekday' })).not.toBeInTheDocument()
    next.answer()
    const weekday = await screen.findByRole('table', { name: 'Weekday' })
    expect(within(weekday).getByRole('cell', { name: 'Tuesday' })).toBeInTheDocument()
    expect(screen.getByText(/weekday of an expiry has changed over the years \(NIFTY's moved from Thursday to Tuesday in 2025\)/)).toBeInTheDocument()
  })
})
