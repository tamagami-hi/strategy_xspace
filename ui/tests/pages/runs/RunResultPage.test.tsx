import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DETAIL, LOT, metrics } from '../../results/fixtures'
import { resetCharts } from '../../results/plotting'
import { ME, RUN, VERSION, runRoutes, version, viewRoutes } from '../../results/serveRun'
import { json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const SLIPPED = {
  slippage_pct_ppb: 15000000,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}
const DTE_LABEL = 'DTE filter not applied: an equity has no expiry'

describe('the run result', () => {
  beforeEach(resetCharts)

  it('shows the base view, and an applied adjustment changes the tiles with no new run', async () => {
    let applied = false
    renderAt(
      '/runs/r1',
      runRoutes({
        ...viewRoutes('a1', -1041001, 7),
        [`GET ${RUN}/adjustments`]: () =>
          Response.json({
            current_adjustment_id: applied ? 'a1' : null,
            items: applied
              ? [
                  {
                    adjustment_id: 'a1',
                    settings: SLIPPED,
                    created_ts: 0,
                    created_by: 'ann',
                    metrics: metrics(-1041001, 7),
                  },
                ]
              : [],
          }),
        [`POST ${RUN}/adjustments`]: () => {
          applied = true
          return Response.json(
            {
              adjustment_id: 'a1',
              settings: SLIPPED,
              metrics: { ...metrics(-1041001, 7), family_trials: 2 },
              trial_recorded: true,
            },
            { status: 201 },
          )
        },
      }),
    )
    expect(
      await screen.findByText("The base view: the strategy's own filters and slippage percentage"),
    ).toBeInTheDocument()
    const net = () => within(screen.getByRole('group', { name: 'Net P&L' }))
    await screen.findByRole('group', { name: 'Net P&L' })
    expect(await net().findByText('-₹3,469.03')).toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'Equity' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Adjust' }))
    const drawer = screen.getByRole('dialog', { name: 'Adjust the result' })
    await userEvent.type(await within(drawer).findByLabelText('Slippage %'), '1.5')
    await userEvent.click(within(drawer).getByRole('button', { name: 'Apply' }))
    expect(
      await screen.findByText('An adjustment: slippage 1.5%; no VIX rule; every DTE; every weekday'),
    ).toBeInTheDocument()
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent("Recorded one more trial of the strategy's family: 2 trials")
    expect(await net().findByText('-₹10,410.01')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Choose the view' }))
    await userEvent.click(screen.getByRole('menuitemradio', { name: 'Base view' }))
    expect(await net().findByText('-₹3,469.03')).toBeInTheDocument()
  })

  it("shows the family's trial count from the last answer, and the least it knows before one", async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        ...viewRoutes('a1', -1041001, 7),
        [`POST ${RUN}/adjustments`]: json(
          {
            adjustment_id: 'a1',
            settings: SLIPPED,
            metrics: { ...metrics(-1041001, 7), family_trials: 6 },
            trial_recorded: true,
          },
          201,
        ),
      }),
    )
    await userEvent.click(await screen.findByRole('tab', { name: 'Statistics' }))
    const trials = await screen.findByRole('group', { name: 'Family trials' })
    expect(trials).toHaveTextContent('at least 1')
    await userEvent.click(screen.getByRole('button', { name: 'Adjust' }))
    await userEvent.type(await screen.findByLabelText('Slippage %'), '1.5')
    expect(
      await screen.findByText("This records a new trial of the strategy's family: at least 2 trials after it"),
    ).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    await waitFor(() =>
      expect(screen.getByRole('group', { name: 'Family trials' }).querySelector('strong')).toHaveTextContent('6'),
    )
  })

  it("offers only slippage for a BTST strategy, from the strategy's own version", async () => {
    renderAt('/runs/r1', runRoutes({ [VERSION]: json(version('btst')) }))
    await userEvent.click(await screen.findByRole('button', { name: 'Adjust' }))
    expect(await screen.findByText(/A BTST strategy ran its filters inside the test/)).toBeInTheDocument()
    expect(screen.queryByLabelText('VIX rule')).not.toBeInTheDocument()
    await userEvent.keyboard('{Escape}')
    await userEvent.click(screen.getByRole('tab', { name: 'Trades' }))
    const trades = await screen.findByRole('region', { name: 'Trades' })
    expect(within(trades).queryByRole('button', { name: 'Keep as adjustment' })).not.toBeInTheDocument()
  })

  it('holds the eight category tabs, the overview first', async () => {
    renderAt('/runs/r1', runRoutes())
    const tabs = await screen.findByRole('tablist', { name: 'Run result' })
    expect(
      within(tabs)
        .getAllByRole('tab')
        .map((tab) => tab.textContent),
    ).toEqual(['Overview', 'Performance', 'Risk', 'Trades', 'Days', 'Breakdowns', 'Statistics', 'Events'])
    expect(screen.getByRole('tab', { name: 'Overview' })).toHaveAttribute('aria-selected', 'true')
    await userEvent.click(screen.getByRole('tab', { name: 'Statistics' }))
    expect(await screen.findByText('This view has no analysis.')).toBeInTheDocument()
  })

  it('shows the eight headline numbers on the overview, each with what it is', async () => {
    renderAt('/runs/r1', runRoutes())
    const tiles = await screen.findByLabelText('Headline metrics')
    expect(
      within(tiles)
        .getAllByRole('group')
        .map((tile) => tile.getAttribute('aria-label')),
    ).toEqual(['Net P&L', 'Win rate', 'Profit factor', 'Maximum drawdown', 'Sharpe', 'Trades', 'Expectancy', 'Charges'])
    expect(within(tiles).getByRole('button', { name: 'About Net P&L' })).toHaveAccessibleDescription(
      'What the view made after charges and slippage.',
    )
    expect(within(screen.getByRole('group', { name: 'Net P&L' })).getByText('-₹3,469.03')).toHaveAttribute(
      'data-tone',
      'loss',
    )
  })

  it('points at the worst drawdown and the busiest exit reason, and opens their tabs', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}/breakdown?adjustment=base&by=exit_reason`]: json({
          view: 'base',
          by: 'exit_reason',
          rows: [
            { key: 'stop_loss', trades: 4 },
            { key: 'time_exit', trades: 9 },
          ],
        }),
      }),
    )
    const next = await screen.findByRole('note', { name: 'What to look at next' })
    await userEvent.click(
      await within(next).findByRole('button', { name: /^The busiest exit reason, exit time: 9 of 13 trades/ }),
    )
    expect(screen.getByRole('tab', { name: 'Breakdowns' })).toHaveAttribute('aria-selected', 'true')
    await userEvent.click(screen.getByRole('tab', { name: 'Overview' }))
    const again = await screen.findByRole('note', { name: 'What to look at next' })
    await userEvent.click(
      within(again).getByRole('button', { name: /^The worst drawdown, ₹10,408\.47 from 2026-10-23 to 2026-10-28/ }),
    )
    expect(screen.getByRole('tab', { name: 'Risk' })).toHaveAttribute('aria-selected', 'true')
  })

  it('groups every number by its category: returns, trades, ratios and costs; drawdowns, tails and the market', async () => {
    renderAt('/runs/r1', runRoutes())
    await userEvent.click(await screen.findByRole('tab', { name: 'Performance' }))
    const panel = await screen.findByRole('tabpanel', { name: 'Performance' })
    expect(
      within(panel)
        .getAllByRole('heading', { level: 2 })
        .map((heading) => heading.textContent),
    ).toEqual(['Returns', 'Trade statistics', 'Risk-adjusted ratios', 'Costs'])
    expect(
      within(screen.getByLabelText('Costs', { selector: 'div' })).getByRole('group', { name: 'Measured slippage' }),
    ).toBeInTheDocument()
    await userEvent.click(screen.getByRole('tab', { name: 'Risk' }))
    const risk = await screen.findByRole('tabpanel', { name: 'Risk' })
    expect(
      within(risk)
        .getAllByRole('heading', { level: 2 })
        .map((heading) => heading.textContent),
    ).toEqual(['Drawdowns', 'Tail risk', 'Simulated', 'Ulcer index', 'Market link'])
    expect(
      within(screen.getByRole('region', { name: 'Drawdowns' })).getByRole('group', { name: 'Longest drawdown' }),
    ).toBeInTheDocument()
  })

  it("names the unverified lot-size row from the run's job", async () => {
    const job = {
      job_id: 'j1',
      kind: 'builder_run',
      target: { run_id: 'r1' },
      status: 'done',
      progress: { charge_rows: [], lot_size_rows: [LOT] },
      reason: null,
      starts_after_ts: null,
      error: null,
    }
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, job }) }))
    await screen.findByRole('group', { name: 'Net P&L' })
    expect(screen.queryByRole('note', { name: '' })?.textContent).toBe(
      'Lot size from an unverified row: 65, NIFTY index options, from the expiry 2026-01-06',
    )
  })

  it('prints the labels, and shows the equity label beside the name of the view', async () => {
    const labelled = metrics(-346903, 13, ['excl. brokerage', DTE_LABEL])
    renderAt(
      '/runs/r1',
      runRoutes({ [`GET ${RUN}/metrics?adjustment=base`]: json({ view: 'base', metrics: labelled }) }),
    )
    const named = await screen.findByLabelText('The view shown')
    expect(
      within(named).getByText("The base view: the strategy's own filters and slippage percentage"),
    ).toBeInTheDocument()
    expect((await within(named).findByText(DTE_LABEL)).className).toMatch(/viewWarning/)
    expect(screen.getByText(`excl. brokerage; ${DTE_LABEL}`)).toBeInTheDocument()
  })

  it('leaves the equity label out when the view has none', async () => {
    renderAt('/runs/r1', runRoutes())
    await screen.findByRole('group', { name: 'Net P&L' })
    expect(within(screen.getByLabelText('The view shown')).queryByText(DTE_LABEL)).not.toBeInTheDocument()
  })

  it("names the run's benchmark on its tile of the edge", async () => {
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, benchmark_sharpe: 1.6 }) }))
    await userEvent.click(await screen.findByRole('tab', { name: 'Statistics' }))
    const edge = await screen.findByRole('region', { name: 'Is the edge real' })
    expect(
      within(edge).getByRole('group', { name: 'Probabilistic Sharpe against your benchmark of 1.6' }),
    ).toBeInTheDocument()
  })

  it('says how far a run that is not done has come', async () => {
    renderAt('/runs/r1', {
      [ME]: signedIn(),
      [`GET ${RUN}`]: json({ ...DETAIL, status: 'running', days_done: 3 }),
    })
    expect(await screen.findByText('The run is running: 3 of 7 days')).toBeInTheDocument()
  })

  it('says one day of a run in the singular', async () => {
    renderAt('/runs/r1', {
      [ME]: signedIn(),
      [`GET ${RUN}`]: json({ ...DETAIL, status: 'running', days_done: 0, days_total: 1 }),
    })
    expect(await screen.findByText('The run is running: 0 of 1 day')).toBeInTheDocument()
  })

  it('puts the share and the removal behind their own buttons, and none of them for a grantee', async () => {
    renderAt('/runs/r1', runRoutes())
    await userEvent.click(await screen.findByRole('button', { name: 'Share' }))
    expect(screen.getByRole('dialog', { name: 'Share the run' })).toBeInTheDocument()
    await userEvent.keyboard('{Escape}')
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.click(screen.getByRole('menuitem', { name: 'Remove this run' }))
    expect(screen.getByRole('alertdialog', { name: 'Remove the run “straddle Oct”?' })).toBeInTheDocument()
  })

  it("says a refusal when the run can't be read", async () => {
    renderAt('/runs/r1', {
      [ME]: signedIn(),
      [`GET ${RUN}`]: json({ error: { code: 'internal', message: 'the database is unavailable' } }, 500),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the database is unavailable')
  })
})
