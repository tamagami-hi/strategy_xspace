import type { QueryClient } from '@tanstack/react-query'
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { windowsOf } from '../../../src/pages/sweeps/WindowsSection'
import { json } from '../admin/serve'
import { page } from '../runs/fixtures'
import { renderAt } from '../../support/routed'
import { SWEEP, trial } from './fixtures'
import { openTab } from './tabs'

const plotly = vi.hoisted(() => ({ react: vi.fn(), purge: vi.fn() }))
vi.mock('../../../src/charts/plotlyBundles', () => ({ plotlyFor: () => Promise.resolve(plotly), preloadPlotly: () => Promise.resolve() }))

const PATH = '/sweeps/w1'
const API = 'GET /api/v1/sweeps/w1'
const TRIALS = `${API}/trials?limit=500`
const SURFACE = `${API}/surface?x=sl_pct&y=entry_time&metric=net_pnl`
const SURFACE_REPLY = {
  x: { name: 'sl_pct', values: [15, 20, 25] },
  y: { name: 'entry_time', values: ['09:20:00', '09:30:00'] },
  metric: 'net_pnl',
  unit: 'paise',
  z: [
    [10000, null, 30050],
    [-500, 20000, null],
  ],
  fixed: { lots: 1 },
}

function routes(patch: Record<string, unknown> = {}) {
  return {
    [API]: json({ ...SWEEP, ...patch }),
    [TRIALS]: json(page([trial(0, 5000), trial(1, null), trial(2, 90000)])),
    [SURFACE]: json(SURFACE_REPLY),
  }
}

function pollOf(client: QueryClient, id: string) {
  const query = client.getQueryCache().find({ queryKey: ['analyses', id] })
  const poll = query?.observers[0]?.options.refetchInterval
  return typeof poll === 'function' && query ? poll(query as never) : poll
}

function indexes() {
  const table = screen.getByRole('table', { name: 'Trials' })
  return within(table).getAllByRole('row').slice(1).map((row) => within(row).getAllByRole('cell')[0].textContent)
}

describe('the sweep result', () => {
  beforeEach(() => {
    plotly.react.mockClear()
  })

  it('names the sweep, its objective, its best trial and the lifetime trial count', async () => {
    renderAt(PATH, routes())
    expect(await screen.findByRole('heading', { name: 'Sweep of straddle, version 2' })).toBeInTheDocument()
    expect(screen.getByText('Grid search by Net P&L, maximise: done, 6 of 6 trials')).toBeInTheDocument()
    const best = screen.getByRole('region', { name: 'Best trial' })
    expect(best).toHaveTextContent('Trial 2: sl_pct 25, entry_time 09:20:00')
    const net = within(best).getByRole('group', { name: 'Net P&L' })
    expect(within(net).getByText('₹900.00')).toBeInTheDocument()
    expect(within(net).getByText('7 days')).toBeInTheDocument()
    expect(within(net).getByText("the sweep's objective")).toBeInTheDocument()
    expect(within(best).getByRole('link', { name: 'Open the run' })).toHaveAttribute('href', '/runs/t2')
    expect(screen.getByText('The strategy has 42 trials in its lifetime; the deflated Sharpe ratio counts every one')).toBeInTheDocument()
    expect(screen.getByText("Each figure is a trial's base view; a trial opens as a run, where it can be adjusted")).toBeInTheDocument()
  })

  it("shows the best trial's headline numbers, each with its basis, and the objective first when it is not one", async () => {
    renderAt(PATH, {
      ...routes({ objective: 'sqn', best_trial: trial(2, -4000) }),
      [`${API}/surface?x=sl_pct&y=entry_time&metric=sqn`]: json({ ...SURFACE_REPLY, metric: 'sqn', unit: 'number' }),
    })
    const best = await screen.findByRole('region', { name: 'Best trial' })
    const tiles = within(best).getAllByRole('group').map((tile) => tile.getAttribute('aria-label'))
    expect(tiles).toEqual(['System Quality Number', 'Net P&L', 'Trades', 'Win rate', 'Maximum drawdown'])
    expect(within(within(best).getByRole('group', { name: 'System Quality Number' })).getByText("the sweep's objective")).toBeInTheDocument()
    const net = within(best).getByRole('group', { name: 'Net P&L' })
    expect(within(net).getByText('-₹40.00')).toHaveAttribute('data-tone', 'loss')
    expect(within(net).getByText('excl. brokerage')).toBeInTheDocument()
  })

  it('puts the walk-forward tab only on a walk-forward', async () => {
    const { view } = renderAt(PATH, routes())
    const tabs = await screen.findAllByRole('tab')
    expect(tabs.map((tab) => tab.textContent)).toEqual(['Summary', 'Is it real', 'Heatmap', 'Analysis'])
    expect(screen.getByRole('tab', { name: 'Summary' })).toHaveAttribute('aria-selected', 'true')
    view.unmount()
    renderAt(PATH, routes({ kind: 'walk_forward' }))
    await screen.findByRole('tab', { name: 'Walk-forward' })
    expect(screen.getAllByRole('tab').map((tab) => tab.textContent)).toEqual(['Summary', 'Walk-forward', 'Is it real', 'Heatmap', 'Analysis'])
  })

  it('finds a trial by its parameters, and keeps one sample of a walk-forward', async () => {
    const params = (value: number) => ({ sl_pct: value, entry_time: '09:20:00' })
    renderAt(PATH, {
      ...routes({ kind: 'walk_forward' }),
      [TRIALS]: json(
        page([
          trial(0, 100, { window: 0, is_oos: false, parameters: params(15) }),
          trial(1, 900, { window: 0, is_oos: false, parameters: params(20) }),
          trial(2, 50, { window: 0, is_oos: true, parameters: params(20) }),
        ]),
      ),
    })
    await screen.findByRole('table', { name: 'Trials' })
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search trials' }), 'sl_pct 20')
    expect(indexes()).toEqual(['1', '2'])
    await userEvent.click(screen.getByRole('button', { name: 'Out of sample' }))
    expect(indexes()).toEqual(['2'])
    await userEvent.click(screen.getByRole('button', { name: 'Out of sample' }))
    await userEvent.click(screen.getByRole('button', { name: 'In sample' }))
    expect(indexes()).toEqual(['1'])
    await userEvent.selectOptions(screen.getByLabelText('Sort by'), 'Trial')
    expect(indexes()).toEqual(['1'])
  })

  it('says one trial in the singular', async () => {
    renderAt(PATH, routes({ trials_total: 1, trials_done: 1, lifetime_trials: 1 }))
    expect(await screen.findByText('Grid search by Net P&L, maximise: done, 1 of 1 trial')).toBeInTheDocument()
    expect(screen.getByText('The strategy has 1 trial in its lifetime; the deflated Sharpe ratio counts every one')).toBeInTheDocument()
  })

  it('shows progress while it runs, and when it is held', async () => {
    renderAt(PATH, routes({ status: 'running', trials_done: 2, best_trial: null }))
    expect(await screen.findByText('Grid search by Net P&L, maximise: running, 2 of 6 trials')).toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Best trial' })).not.toBeInTheDocument()
  })

  it('sorts by the objective first, its best on top, and an absent value last either way', async () => {
    renderAt(PATH, routes())
    await screen.findByRole('table', { name: 'Trials' })
    expect(indexes()).toEqual(['2', '0', '1'])
    await userEvent.selectOptions(screen.getByLabelText('Order'), 'lowest first')
    expect(indexes()).toEqual(['0', '2', '1'])
  })

  it('sorts by a chosen parameter or metric', async () => {
    renderAt(PATH, routes())
    await screen.findByRole('table', { name: 'Trials' })
    await userEvent.selectOptions(screen.getByLabelText('Sort by'), 'sl_pct')
    await userEvent.selectOptions(screen.getByLabelText('Order'), 'highest first')
    expect(indexes()).toEqual(['2', '1', '0'])
    await userEvent.selectOptions(screen.getByLabelText('Sort by'), 'Trades')
    await userEvent.selectOptions(screen.getByLabelText('Order'), 'lowest first')
    expect(indexes()).toEqual(['0', '1', '2'])
  })

  it("shows each trial's parameters, metrics with their basis, and its run, an unknown value as unknown", async () => {
    renderAt(PATH, routes())
    const table = await screen.findByRole('table', { name: 'Trials' })
    expect(within(table).getAllByRole('columnheader').map((cell) => cell.textContent)).toEqual([
      'Trial',
      'sl_pct',
      'entry_time',
      'lots',
      'Net P&L',
      'Trades',
      'Win rate',
      'Maximum drawdown',
      'Run',
    ])
    expect(table).toHaveTextContent('₹900.00 7 days')
    expect(within(table).getAllByRole('link', { name: 'Open' })[0]).toHaveAttribute('href', '/runs/t2')
    const rows = within(table).getAllByRole('row')
    expect(rows[3]).toHaveTextContent('unknown 7 days')
  })

  it('adds the objective as a column when it is not a headline one', async () => {
    renderAt(PATH, {
      ...routes({ objective: 'sqn' }),
      [`${API}/surface?x=sl_pct&y=entry_time&metric=sqn`]: json({ ...SURFACE_REPLY, metric: 'sqn', unit: 'number' }),
    })
    const table = await screen.findByRole('table', { name: 'Trials' })
    expect(within(table).getByRole('columnheader', { name: 'System Quality Number' })).toBeInTheDocument()
  })

  it('reads every page of the trials', async () => {
    renderAt(PATH, {
      ...routes(),
      [TRIALS]: json(page([trial(0, 5000)], 'more')),
      [`${TRIALS}&cursor=more`]: json(page([trial(1, 90000)])),
    })
    await screen.findByRole('table', { name: 'Trials' })
    await waitFor(() => expect(indexes()).toEqual(['1', '0']))
  })

  it('draws the parameter heatmap through PlotlyFigure with a gap for an absent cell, naming the others', async () => {
    renderAt(PATH, routes())
    await openTab('Heatmap')
    expect(await screen.findByText('Others fixed at the best trial: lots 1')).toBeInTheDocument()
    await waitFor(() => expect(plotly.react).toHaveBeenCalled())
    const [node, data, layout] = plotly.react.mock.calls[0]
    expect(node).toBe(screen.getByRole('img', { name: 'Net P&L by sl_pct and entry_time' }))
    expect(data[0]).toMatchObject({
      type: 'heatmap',
      x: [15, 20, 25],
      y: ['09:20:00', '09:30:00'],
      z: [
        [100, null, 300.5],
        [-5, 200, null],
      ],
      text: [
        ['₹100.00', '', '₹300.50'],
        ['-₹5.00', '₹200.00', ''],
      ],
      hoverongaps: false,
    })
    expect(layout).toMatchObject({ xaxis: { title: { text: 'sl_pct' }, type: 'category' } })
  })

  it('asks again for the parameters and the metric chosen', async () => {
    const { sent } = renderAt(PATH, {
      ...routes(),
      [`${API}/surface?x=entry_time&y=sl_pct&metric=win_rate`]: json({ ...SURFACE_REPLY, metric: 'win_rate', unit: 'ratio' }),
    })
    await openTab('Heatmap')
    await screen.findByText('Others fixed at the best trial: lots 1')
    await userEvent.selectOptions(screen.getByLabelText('Across'), 'entry_time')
    await userEvent.selectOptions(screen.getByLabelText('Down'), 'sl_pct')
    await userEvent.selectOptions(screen.getByLabelText('Metric'), 'win_rate')
    await waitFor(() => expect(sent.some((each) => each.path.endsWith('x=entry_time&y=sl_pct&metric=win_rate'))).toBe(true))
  })

  it('says a heatmap needs two parameters that vary', async () => {
    renderAt(PATH, routes({ parameters: { sl_pct: [15, 20], lots: [1] } }))
    await openTab('Heatmap')
    expect(await screen.findByText('A heatmap needs two parameters that vary')).toBeInTheDocument()
  })

  it('asks nothing of the same parameter on both axes', async () => {
    const { sent } = renderAt(PATH, routes())
    await openTab('Heatmap')
    await screen.findByText('Others fixed at the best trial: lots 1')
    await userEvent.selectOptions(screen.getByLabelText('Down'), 'sl_pct')
    expect(await screen.findByText('Choose two different parameters')).toBeInTheDocument()
    expect(sent.some((each) => each.path.includes('x=sl_pct&y=sl_pct'))).toBe(false)
  })

  it("shows why a heatmap or the trials could not be read", async () => {
    renderAt(PATH, {
      ...routes(),
      [TRIALS]: json({ error: { code: 'internal', message: 'the trials could not be read' } }, 500),
      [SURFACE]: json({ error: { code: 'internal', message: 'the surface could not be read' } }, 500),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the trials could not be read')
    await openTab('Heatmap')
    expect(await screen.findByRole('alert')).toHaveTextContent('the surface could not be read')
  })

  it('shows why the sweep could not be read', async () => {
    renderAt(PATH, {})
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
  })
})

describe('the walk-forward windows', () => {
  const params = (value: number) => ({ sl_pct: value, entry_time: '09:20:00' })
  const TRIALS_WF = [
    trial(0, 100, { window: 0, is_oos: false, parameters: params(15), run_id: 'a' }),
    trial(1, 900, { window: 0, is_oos: false, parameters: params(20), run_id: 'b' }),
    trial(2, 50, { window: 0, is_oos: true, parameters: params(20), run_id: 'c' }),
    trial(3, 700, { window: 1, is_oos: false, parameters: params(25), run_id: 'd' }),
  ]

  it("pairs each window's out-of-sample trial with the in-sample trial it froze", () => {
    const windows = windowsOf(TRIALS_WF as never)
    expect(windows.map((each) => [each.window, each.inSample?.run_id, each.outOfSample?.run_id])).toEqual([
      [0, 'b', 'c'],
      [1, undefined, undefined],
    ])
  })

  it('shows them for a walk-forward, in-sample best against out of sample, and for no other kind', async () => {
    renderAt(PATH, {
      ...routes({ kind: 'walk_forward' }),
      [TRIALS]: json(page(TRIALS_WF)),
    })
    expect(await screen.findByRole('table', { name: 'Trials' })).toBeInTheDocument()
    await openTab('Walk-forward')
    const table = await screen.findByRole('table', { name: 'Walk-forward windows' })
    const rows = within(table).getAllByRole('row').slice(1)
    await waitFor(() => expect(rows[0]).toHaveTextContent('₹9.00 7 days'))
    expect(rows[0]).toHaveTextContent('sl_pct 20, entry_time 09:20:00')
    expect(rows[0]).toHaveTextContent('₹0.50 7 days')
    expect(within(rows[0]).getByRole('link', { name: 'Open in sample' })).toHaveAttribute('href', '/runs/b')
    expect(within(rows[0]).getByRole('link', { name: 'Open out of sample' })).toHaveAttribute('href', '/runs/c')
  })

  it('draws no windows for a plain sweep', async () => {
    renderAt(PATH, routes())
    await screen.findByRole('table', { name: 'Trials' })
    expect(screen.queryByRole('tab', { name: 'Walk-forward' })).not.toBeInTheDocument()
    expect(screen.queryByRole('table', { name: 'Walk-forward windows' })).not.toBeInTheDocument()
  })
})

describe("the sweep's analysis", () => {
  const ANALYSIS = 'GET /api/v1/analyses/a1'

  beforeEach(() => {
    plotly.react.mockClear()
  })

  it('says analysis queued, and when it starts, until it is done', async () => {
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'queued', starts_after_ts: Date.UTC(2026, 9, 30, 10, 10), summary: null, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    expect(await screen.findByText('analysis queued, starts after 15:40')).toBeInTheDocument()
  })

  it('promises no analysis to a finished sweep that has none', async () => {
    renderAt(PATH, routes())
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(within(section).getByText('This sweep has no analysis.')).toBeInTheDocument()
  })

  it('says the analysis comes after a sweep still working', async () => {
    renderAt(PATH, routes({ status: 'running', trials_done: 2, best_trial: null }))
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(within(section).getByText('The analysis comes when the sweep is done.')).toBeInTheDocument()
    expect(section).not.toHaveTextContent('analysis queued')
  })

  it.each(['failed', 'cancelled'])('says a %s sweep did not finish, and promises no analysis', async (status) => {
    renderAt(PATH, routes({ status, best_trial: null }))
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(within(section).getByText('This sweep did not finish, so it has no analysis.')).toBeInTheDocument()
    expect(section).not.toHaveTextContent('analysis queued')
  })

  it('says a cancelled analysis was cancelled, whatever an earlier try left, and stops reading it', async () => {
    const { client } = renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'cancelled', starts_after_ts: null, summary: { error: 'an earlier failure' }, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(await within(section).findByRole('alert')).toHaveTextContent('The analysis was cancelled')
    expect(section).not.toHaveTextContent('analysis queued')
    expect(pollOf(client, 'a1')).toBe(false)
  })

  it.each(['claimed', 'running'])('says a %s analysis is running, and keeps reading it', async (status) => {
    const { client } = renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status, starts_after_ts: null, summary: null, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    expect(await screen.findByText('analysis running')).toBeInTheDocument()
    expect(pollOf(client, 'a1')).toBeGreaterThan(0)
  })

  it('draws each figure the worker returned, and names what failed in a partial report', async () => {
    const figure = { data: [{ type: 'bar', x: [1], y: [2] }], layout: { title: { text: 'PBO' } } }
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1', parameters: { sl_pct: [15, 20] } }),
      [ANALYSIS]: json({
        status: 'done',
        starts_after_ts: null,
        summary: { status: 'partial', failed: ['cscv'], tables: 1, figures: 1 },
        figures: ['pbo'],
        tables: [],
      }),
      [`${ANALYSIS}/figures/pbo`]: json(figure),
    })
    await openTab('Analysis')
    expect(await screen.findByRole('img', { name: 'pbo' })).toBeInTheDocument()
    await waitFor(() => expect(plotly.react).toHaveBeenCalled())
    expect(plotly.react.mock.calls[0][1]).toEqual(figure.data)
    expect(screen.getByText('A partial report: cscv failed')).toBeInTheDocument()
  })

  it("groups the worker's figures under readable headings, and opens the whole analysis", async () => {
    const figures = ['sweep_heatmap_entry_time_sl_pct', 'pbo_scatter', 'sweep_stability_sl_pct', 'pbo']
    const figure = { data: [{ type: 'bar', x: [1], y: [2] }] }
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'done', starts_after_ts: null, summary: null, figures, tables: [] }),
      ...Object.fromEntries(figures.map((name) => [`${ANALYSIS}/figures/${name}`, json(figure)])),
    })
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(within(section).getByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/a1')
    const groups = within(section).getAllByRole('region').map((each) => each.getAttribute('aria-label'))
    expect(groups).toEqual(['Overfitting', 'Around the best trial', 'Parameter pairs', 'Other figures'])
    const pairs = within(section).getByRole('region', { name: 'Parameter pairs' })
    expect(within(pairs).getByRole('heading', { name: 'entry_time and sl_pct' })).toBeInTheDocument()
    expect(await within(pairs).findByRole('img', { name: 'entry_time and sl_pct' })).toBeInTheDocument()
    expect(within(section).getByRole('heading', { name: 'The chosen trial in and out of sample' })).toBeInTheDocument()
    expect(within(section).getByRole('heading', { name: 'sl_pct around the best trial' })).toBeInTheDocument()
  })

  it('says when the analysis failed', async () => {
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'failed', starts_after_ts: null, summary: null, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    expect(await screen.findByText('The analysis failed')).toBeInTheDocument()
  })

  it('shows why a figure or the analysis could not be read', async () => {
    renderAt(PATH, { ...routes({ analysis_id: 'gone', parameters: { sl_pct: [15, 20] } }) })
    await openTab('Analysis')
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
  })
})
