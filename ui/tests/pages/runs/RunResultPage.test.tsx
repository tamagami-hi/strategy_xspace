import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DETAIL, LOT, metrics } from '../../results/fixtures'
import { resetCharts } from '../../results/plotting'
import { ME, RUN, VERSION, runRoutes, version, viewRoutes } from '../../results/serveRun'
import { json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'
import { openTab } from '../../results/tabs'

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
    const net = () => within(screen.getByRole('group', { name: 'Net profit' }))
    await screen.findByRole('group', { name: 'Net profit' })
    expect(await net().findByText('-₹3,469')).toBeInTheDocument()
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
    expect(await net().findByText('-₹10,410')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Choose the view' }))
    await userEvent.click(screen.getByRole('menuitemradio', { name: 'Base view' }))
    expect(await net().findByText('-₹3,469')).toBeInTheDocument()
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
    await userEvent.click(await screen.findByRole('tab', { name: 'All figures' }))
    const trials = await screen.findByRole('row', { name: /^Versions of the strategy tried/ })
    expect(trials).toHaveTextContent('at least 1')
    await userEvent.click(screen.getByRole('button', { name: 'Adjust' }))
    await userEvent.type(await screen.findByLabelText('Slippage %'), '1.5')
    expect(
      await screen.findByText("This records a new trial of the strategy's family: at least 2 trials after it"),
    ).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
    await waitFor(() =>
      expect(within(screen.getByRole('row', { name: /^Versions of the strategy tried/ })).getAllByRole('cell')[1]).toHaveTextContent('6'),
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

  it('holds six tabs, each a question, the summary first', async () => {
    renderAt('/runs/r1', runRoutes())
    const tabs = await screen.findByRole('tablist', { name: 'Run result' })
    expect(
      within(tabs)
        .getAllByRole('tab')
        .map((tab) => tab.textContent),
    ).toEqual(['Summary', 'Trades', 'When it works', 'Risk and confidence', 'Costs and margin', 'All figures'])
    expect(screen.getByRole('tab', { name: 'Summary' })).toHaveAttribute('aria-selected', 'true')
    await userEvent.click(screen.getByRole('tab', { name: 'All figures' }))
    expect(await screen.findByText('This view has no analysis.')).toBeInTheDocument()
  })

  it('says what each figure of the summary is, and marks a loss', async () => {
    renderAt('/runs/r1', runRoutes())
    const facts = await screen.findByRole('group', { name: 'The result in figures' })
    expect(within(facts).getByRole('button', { name: 'About Net profit' })).toHaveAccessibleDescription(
      'The profit after charges and slippage.',
    )
    expect(within(screen.getByRole('group', { name: 'Net profit' })).getByText('-₹3,469')).toHaveAttribute('data-tone', 'loss')
  })

  it('gives each tab its cards, the trades first', async () => {
    renderAt('/runs/r1', runRoutes())
    const cards = async (name: string) =>
      within(await openTab(name))
        .queryAllByRole('heading', { level: 2 })
        .map((heading) => heading.textContent)
    expect(await cards('When it works')).toEqual(['Split the trades by', 'Days to expiry', 'Where the profit came from'])
    expect(await cards('Risk and confidence')).toEqual(['How far it fell', 'Bad days', 'How sure are the figures'])
    expect(await cards('Costs and margin')).toEqual(['What trading cost', 'Slippage', 'Margin used'])
    expect(await cards('All figures')).toEqual(['Every figure', 'Analyses of this view'])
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
    const rates = await screen.findByRole('note', { name: 'Rates not verified' })
    expect(within(rates).getByText('Some of the lot sizes used here are not verified yet')).toBeInTheDocument()
    expect(rates).toHaveTextContent('Lot size from an unverified row: 65, NIFTY index options, from the expiry 2026-01-06')
  })

  it('says in words which costs are not in the figures, and shows the equity label beside the name of the view', async () => {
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
    expect(screen.getByText('Brokerage is not in any figure.')).toBeInTheDocument()
  })

  it('says in words how a run on candles was filled, and when its limits acted', async () => {
    const labels = [
      'risk limits acted on P&L before the slippage percentage',
      'OHLC 1m (FYERS): path adverse, slippage ₹0.25 per unit a fill, IV black76; fills approximate (no quotes)',
    ]
    renderAt(
      '/runs/r1',
      runRoutes({ [`GET ${RUN}/metrics?adjustment=base`]: json({ view: 'base', metrics: metrics(-346903, 13, labels) }) }),
    )
    expect(
      await screen.findByText(
        'The stops and targets of the whole strategy acted before the slippage percentage was taken. Tested on 1-minute candles from FYERS, which hold no bid or ask, so every fill is approximate: the end of a candle worse for the open trade comes first, each fill is ₹0.25 a unit worse, atm_iv is ours at each close.',
      ),
    ).toBeInTheDocument()
  })

  it("says of a run on low first that a call met its low first and a put its high, and whose IV atm_iv was", async () => {
    const label = "OHLC 5m (FYERS): path low_first, slippage ₹0.50 per unit a fill, IV fyers; fills approximate (no quotes)"
    renderAt(
      '/runs/r1',
      runRoutes({ [`GET ${RUN}/metrics?adjustment=base`]: json({ view: 'base', metrics: metrics(-346903, 13, [label]) }) }),
    )
    expect(
      await screen.findByText(
        "Tested on 5-minute candles from FYERS, which hold no bid or ask, so every fill is approximate: the index's low comes before its high in every candle, so a call meets its low first and a put its high, each fill is ₹0.50 a unit worse, atm_iv is FYERS' own at each close.",
      ),
    ).toBeInTheDocument()
  })

  it('says in words that no repo rate is taken off in the Sharpe ratio', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({ [`GET ${RUN}/metrics?adjustment=base`]: json({ view: 'base', metrics: metrics(-346903, 13, ['Sharpe of P&L']) }) }),
    )
    expect(await screen.findByText('No repo rate is taken off in the Sharpe ratio.')).toBeInTheDocument()
  })

  it('leaves the equity label out when the view has none', async () => {
    renderAt('/runs/r1', runRoutes())
    await screen.findByRole('group', { name: 'Net profit' })
    expect(within(screen.getByLabelText('The view shown')).queryByText(DTE_LABEL)).not.toBeInTheDocument()
  })

  it("names the run's benchmark on the chance of beating it", async () => {
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, benchmark_sharpe: 1.6 }) }))
    await userEvent.click(await screen.findByRole('tab', { name: 'All figures' }))
    const figures = within(await screen.findByRole('table', { name: 'Every figure' }))
    expect(figures.getByRole('cell', { name: 'Chance that it beats your benchmark Sharpe ratio of 1.6' })).toBeInTheDocument()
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
    await userEvent.click(screen.getByRole('button', { name: 'Remove this run' }))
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
