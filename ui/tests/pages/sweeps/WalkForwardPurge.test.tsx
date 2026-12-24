import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { CATALOGUE } from '../../builder/catalogue'
import { metrics } from '../../results/fixtures'
import { changes, json } from '../admin/serve'
import { page } from '../runs/fixtures'
import { RANGE, strategyRoutes } from '../runs/setupFixtures'
import { renderAt } from '../../support/routed'
import { PARAMETERS, SWEEP, trial } from './fixtures'
import { openTab } from './tabs'

const plotly = vi.hoisted(() => ({ react: vi.fn(), purge: vi.fn() }))
vi.mock('../../../src/charts/plotlyBundles', () => ({ plotlyFor: () => Promise.resolve(plotly), preloadPlotly: () => Promise.resolve() }))

const SETUP = '/sweeps/new?strategy=s1&version=1'
const LIFETIME = 'GET /api/v1/sweeps?strategy_id=s1&limit=1'
const CREATED = { sweep_id: 'w1', trials_total: 7, job_id: 'j1', starts_after_ts: null }
const PATH = '/sweeps/w1'
const API = 'GET /api/v1/sweeps/w1'
const TRIALS = `${API}/trials?limit=500`
const SURFACE = `${API}/surface?x=sl_pct&y=entry_time&metric=net_pnl`
const ANALYSIS = 'GET /api/v1/analyses/a1'
const SPLIT = { in_sample_days: 2, out_of_sample_days: 1, anchored: false, step_days: 1, cpcv_groups: null }
const PARAMS = { sl_pct: 20, entry_time: '09:20:00' }
const PURGED =
  "everything entered at or after the first spanning trade's decision is held out, companion legs and later trades too, even those closed inside the in-sample, and an embargo follows"
const KEPT_PURGE = 'in-sample trades still held at the split are dropped, and an embargo follows'
const HEADER = 'Held out by the purge'
const HELD_OUT = "3 trades held out from the first spanning trade's decision on"
const DROPPED_HEADER = "Dropped at the window's end"
const DROPPED = "Trades dropped at the tested windows' ends"
const TESTED_LABEL = "2 trades held out from the first spanning trade's decision on"

function setupRoutes(strategyType: object) {
  return {
    ...strategyRoutes({ parameters: PARAMETERS, strategy_type: strategyType }),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    [LIFETIME]: json({ items: [{ lifetime_trials: 42 }], next_cursor: null, total: 1 }),
    'POST /api/v1/sweeps/walk-forward': json(CREATED, 202),
  }
}

async function walkForward(inSample: string) {
  await screen.findByRole('table', { name: 'The parameters' })
  await userEvent.selectOptions(screen.getByLabelText('Objective'), 'net_pnl')
  await userEvent.click(screen.getByRole('checkbox', { name: 'Walk-forward' }))
  await userEvent.type(screen.getByLabelText('In-sample days'), inSample)
  await userEvent.type(screen.getByLabelText('Out-of-sample days'), '1')
  await userEvent.type(screen.getByLabelText('Step days'), '1')
  await userEvent.click(screen.getByRole('radio', { name: 'rolling' }))
}

function purgedTrial(index: number, net: number, labels: string[], patch: object) {
  return trial(index, net, { parameters: PARAMS, ...patch, metrics: { ...metrics(net, 3, labels), net_pnl: { value: net, n: 2, unit: 'paise' } } })
}

function testedTrial(index: number, dropped: number, labels: string[], run: string) {
  const metrics = purgedTrial(index, 40, labels, {}).metrics
  return trial(index, 40, { window: index, is_oos: true, parameters: PARAMS, run_id: run, metrics: { ...metrics, trades_dropped: dropped } })
}

const HELD_TRIALS = [
  purgedTrial(0, 900, ['excl. brokerage', '2 trades purged at the split'], { window: 0, is_oos: false, run_id: 'a' }),
  purgedTrial(1, 100, ['excl. brokerage'], { window: 0, is_oos: false, run_id: 'b', parameters: { sl_pct: 25, entry_time: '09:20:00' } }),
  trial(2, null, { window: 0, is_oos: true, parameters: PARAMS, run_id: 'c' }),
  purgedTrial(3, 50, ['excl. brokerage', HELD_OUT], { window: 0, is_oos: false, run_id: 'd', parameters: { sl_pct: 30, entry_time: '09:20:00' } }),
  testedTrial(1, 2, ['excl. brokerage', TESTED_LABEL], 'e'),
  testedTrial(2, 0, ['excl. brokerage'], 'f'),
]

function resultRoutes(split: object | null = { ...SPLIT, embargo_sessions: 1 }, patch: object = {}) {
  return {
    [API]: json({ ...SWEEP, kind: 'walk_forward', split, ...patch }),
    [TRIALS]: json(page(HELD_TRIALS)),
    [SURFACE]: json({
      x: { name: 'sl_pct', values: [20, 25] },
      y: { name: 'entry_time', values: ['09:20:00', '09:30:00'] },
      metric: 'net_pnl',
      unit: 'paise',
      z: [
        [100, 200],
        [300, 400],
      ],
      fixed: {},
    }),
  }
}

function report(params: object) {
  const item = { value: null, n: 0, unit: 'paise', method: 'stitched', params }
  return json({ status: 'complete', items: { 'walk_forward.net_pnl': item }, failed: [], missing: {}, figures: [], tables: [] })
}

function done(reply: ReturnType<typeof json>) {
  return {
    ...resultRoutes(undefined, { analysis_id: 'a1' }),
    [ANALYSIS]: json({ status: 'done', starts_after_ts: null, summary: null, figures: [], tables: [] }),
    [`${ANALYSIS}/report`]: reply,
  }
}

describe('a walk-forward of a held strategy, set up', () => {
  it('starts a BTST walk-forward, its embargo counted in the windows and said', async () => {
    const { sent } = renderAt(SETUP, setupRoutes({ type: 'btst', exit_next_day_at: '09:20:00' }))
    await walkForward('2')
    expect(screen.getByRole('status', { name: 'Trial count' })).toHaveTextContent(
      '18 trials in each of 4 windows, each best run once out of sample: 76 trials',
    )
    expect(
      screen.getByText(
        "Everything entered at or after the first spanning trade's decision is held out, companion legs and later trades too, even those closed inside the in-sample, and an embargo of 1 session follows",
      ),
    ).toBeInTheDocument()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(changes(sent).filter((each) => each.path === '/api/v1/sweeps/walk-forward')).toHaveLength(1))
  })

  it("keeps a positional strategy's Start off while the range holds no window with its embargo", async () => {
    renderAt(SETUP, setupRoutes({ type: 'positional', entry_dte: 5, exit_dte: 1, exit_at: '15:15:00' }))
    await walkForward('3')
    expect(await screen.findByRole('list', { name: 'Why the sweep cannot start' })).toHaveTextContent(
      'The 7 days of the range hold no window of 8 days, its embargo of 4 among them',
    )
    expect(screen.getByRole('button', { name: 'Start' })).toBeDisabled()
  })

  it('says an intraday walk-forward has nothing to purge', async () => {
    renderAt(SETUP, setupRoutes({ type: 'intraday' }))
    await walkForward('2')
    expect(screen.getByText('No position outlives a session, so nothing is purged')).toBeInTheDocument()
  })
})

describe('a walk-forward of a held strategy, read', () => {
  it('says in the trials, the windows and the best trial which of them left positions out', async () => {
    const said = '2 positions left out: an exit had no price'
    const left = [
      purgedTrial(0, 900, ['excl. brokerage', said], { window: 0, is_oos: false, run_id: 'a' }),
      testedTrial(0, 0, ['excl. brokerage', said], 'e'),
      purgedTrial(1, 100, ['excl. brokerage'], { window: 1, is_oos: false, run_id: 'b' }),
    ]
    renderAt(PATH, { ...resultRoutes(undefined, { best_trial: left[0] }), [TRIALS]: json(page(left)) })
    expect(await screen.findByRole('region', { name: 'Best trial' })).toHaveTextContent(said)
    const trials = await screen.findByRole('table', { name: 'Trials' })
    expect(within(trials).getByRole('columnheader', { name: 'Positions left out' })).toBeInTheDocument()
    await waitFor(() => expect(within(trials).getAllByText(said)).toHaveLength(2))
    await openTab('Walk-forward')
    const windows = await screen.findByRole('table', { name: 'Walk-forward windows' })
    await waitFor(() => expect(within(windows).getByText(`In sample: ${said}. Out of sample: ${said}`)).toBeInTheDocument())
  })

  it('gives neither table the column where no trial left one out', async () => {
    renderAt(PATH, resultRoutes())
    await screen.findByRole('table', { name: 'Trials' })
    expect(screen.queryByRole('columnheader', { name: 'Positions left out' })).not.toBeInTheDocument()
    await openTab('Walk-forward')
    await screen.findByRole('table', { name: 'Walk-forward windows' })
    expect(screen.queryByRole('columnheader', { name: 'Positions left out' })).not.toBeInTheDocument()
  })

  it('names the embargo of the split', async () => {
    renderAt(PATH, resultRoutes())
    await openTab('Walk-forward')
    const section = await screen.findByRole('region', { name: 'The walk-forward windows' })
    expect(within(section).getByText('Embargo: 1 session between each in-sample and its out-of-sample')).toBeInTheDocument()
  })

  it('says an embargo of no sessions, and says a split kept before embargoes is unknown', async () => {
    const { view } = renderAt(PATH, resultRoutes({ ...SPLIT, embargo_sessions: 0 }))
    await openTab('Walk-forward')
    expect(await screen.findByText('Embargo: 0 sessions')).toBeInTheDocument()
    view.unmount()
    renderAt(PATH, resultRoutes(SPLIT))
    await openTab('Walk-forward')
    expect(await screen.findByText('Embargo: unknown, this walk-forward was kept before its split named one')).toBeInTheDocument()
  })

  it("shows each trial's purge label, kept or new, none for a trial with no such label, and unknown for a tested trial kept with no count", async () => {
    renderAt(PATH, resultRoutes())
    const table = await screen.findByRole('table', { name: 'Trials' })
    const headers = within(table).getAllByRole('columnheader').map((cell) => cell.textContent)
    expect(headers).toContain(HEADER)
    const cellOf = (run: string) => {
      const row = within(table).getAllByRole('row').find((each) => within(each).queryByRole('link', { name: 'Open' })?.getAttribute('href') === `/runs/${run}`)
      return within(row as HTMLElement).getAllByRole('cell')[headers.indexOf(HEADER)].textContent
    }
    expect(cellOf('a')).toBe('2 trades purged at the split')
    expect(cellOf('d')).toBe(HELD_OUT)
    expect(cellOf('b')).toBe('none')
    expect(cellOf('c')).toBe('unknown')
    expect(cellOf('e')).toBe(TESTED_LABEL)
    expect(cellOf('f')).toBe('none')
  })

  it("shows the chosen trial's purge label in its window", async () => {
    renderAt(PATH, resultRoutes())
    await openTab('Walk-forward')
    const table = await screen.findByRole('table', { name: 'Walk-forward windows' })
    expect(within(table).getAllByRole('columnheader').map((cell) => cell.textContent)).toContain(HEADER)
    expect(within(table).getAllByRole('row')[1]).toHaveTextContent('2 trades purged at the split')
  })

  it("shows what each window dropped at its end, and unknown for one kept with no count", async () => {
    renderAt(PATH, resultRoutes())
    await openTab('Walk-forward')
    const table = await screen.findByRole('table', { name: 'Walk-forward windows' })
    const headers = within(table).getAllByRole('columnheader').map((cell) => cell.textContent)
    const dropped = within(table)
      .getAllByRole('row')
      .slice(1)
      .map((row) => within(row).getAllByRole('cell')[headers.indexOf(DROPPED_HEADER)].textContent)
    expect(dropped).toEqual(['unknown', TESTED_LABEL, 'none'])
  })

  it('shows the count of trades dropped beside the stitched figures, a real 0 as 0', async () => {
    const { view } = renderAt(PATH, done(report({ embargo_sessions: 1, purge: PURGED, trades_dropped: 3 })))
    await openTab('Analysis')
    const analysis = await screen.findByRole('region', { name: 'The analysis' })
    expect(await within(analysis).findByText(`${DROPPED}: 3`)).toBeInTheDocument()
    view.unmount()
    renderAt(PATH, done(report({ embargo_sessions: 0, purge: PURGED, trades_dropped: 0 })))
    await openTab('Analysis')
    expect(await screen.findByText(`${DROPPED}: 0`)).toBeInTheDocument()
  })

  it('says a report with no count leaves it unknown, never 0', async () => {
    const unknown = `${DROPPED}: unknown, the report does not count them`
    const { view } = renderAt(PATH, done(report({ embargo_sessions: 1, purge: KEPT_PURGE })))
    await openTab('Analysis')
    expect(await screen.findByText(unknown)).toBeInTheDocument()
    view.unmount()
    renderAt(PATH, done(report({ embargo_sessions: 1, purge: PURGED, trades_dropped: null })))
    await openTab('Analysis')
    expect(await screen.findByText(unknown)).toBeInTheDocument()
  })

  it("reads the report's purge, even when the stitched figures are unknown", async () => {
    renderAt(PATH, done(report({ reason: 'a day of unknown P&L', embargo_sessions: 1, purge: PURGED })))
    await openTab('Analysis')
    const analysis = await screen.findByRole('region', { name: 'The analysis' })
    expect(await within(analysis).findByText(`Purge: ${PURGED}`)).toBeInTheDocument()
  })

  it("reads a report's purge in the words it was kept with", async () => {
    renderAt(PATH, done(report({ embargo_sessions: 1, purge: KEPT_PURGE })))
    await openTab('Analysis')
    expect(await screen.findByText(`Purge: ${KEPT_PURGE}`)).toBeInTheDocument()
  })

  it('says a report that does not name the purge leaves it unknown', async () => {
    renderAt(PATH, done(report({ reason: 'a day of unknown P&L' })))
    await openTab('Analysis')
    expect(await screen.findByText('Purge: unknown, the report does not name it')).toBeInTheDocument()
  })

  it('shows why the report could not be read', async () => {
    renderAt(PATH, done(json({ error: { code: 'internal', message: 'the report could not be read' } }, 500)))
    await openTab('Analysis')
    expect(await screen.findByRole('alert')).toHaveTextContent('the report could not be read')
  })

  it('reads no report for a plain sweep, which has no split', async () => {
    const { sent } = renderAt(PATH, {
      ...resultRoutes(null, { kind: 'grid', analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'done', starts_after_ts: null, summary: null, figures: [], tables: [] }),
    })
    await screen.findByRole('table', { name: 'Trials' })
    expect(screen.queryByRole('tab', { name: 'Walk-forward' })).not.toBeInTheDocument()
    expect(screen.queryByText(/^Embargo:/)).not.toBeInTheDocument()
    expect(within(screen.getByRole('table', { name: 'Trials' })).queryByRole('columnheader', { name: HEADER })).not.toBeInTheDocument()
    await openTab('Analysis')
    await screen.findByRole('link', { name: 'Open this analysis' })
    await waitFor(() => expect(screen.queryByText('Reading the analysis…')).not.toBeInTheDocument())
    expect(sent.some((each) => each.path.endsWith('/report'))).toBe(false)
  })
})
