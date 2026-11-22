import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/PriceChart'
import { DETAIL, LOT, metrics } from '../../results/fixtures'
import { chart, drawn, resetCharts } from '../../results/plotting'
import { ME, RUN, VERSION, runRoutes, version, viewRoutes } from '../../results/serveRun'
import { json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const AT = 1792381801000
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
      await within(next).findByRole('button', { name: /^The busiest exit reason, time_exit: 9 of 13 trades/ }),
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
        expect.objectContaining({ time: chartTime(AT), text: 'sell leg 1', position: 'aboveBar' }),
      ]),
    )
    expect(await screen.findByRole('img', { name: 'Daily P&L' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('tab', { name: 'Risk' }))
    expect(await screen.findByRole('img', { name: 'Underwater' })).toBeInTheDocument()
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
    expect(await screen.findByText('The first 1 of 1,200 fills are marked')).toBeInTheDocument()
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
        expect.objectContaining({ time: chartTime(day), text: 'buy leg 2', position: 'belowBar' }),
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
      'Lot size from an unverified row: 65, NIFTY index_option, from the expiry 2026-01-06',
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

  it('puts the share and the delete behind their own buttons, and none of them for a grantee', async () => {
    renderAt('/runs/r1', runRoutes())
    await userEvent.click(await screen.findByRole('button', { name: 'Share' }))
    expect(screen.getByRole('dialog', { name: 'Share the run' })).toBeInTheDocument()
    await userEvent.keyboard('{Escape}')
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.click(screen.getByRole('menuitem', { name: 'Delete this run' }))
    expect(screen.getByRole('alertdialog', { name: 'Delete this run' })).toBeInTheDocument()
  })

  it("says a refusal when the run can't be read", async () => {
    renderAt('/runs/r1', {
      [ME]: signedIn(),
      [`GET ${RUN}`]: json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
  })
})
