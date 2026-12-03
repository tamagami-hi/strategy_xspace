import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { compareFigure } from '../../../src/charts/CompareEquity'
import { MIN_SHARED_DAYS, correlation } from '../../../src/results/correlation'
import { compareIds } from '../../../src/pages/compare/ComparePage'
import { DETAIL, metrics } from '../../results/fixtures'
import { THEME } from '../../charts/themes'
import { LATE_LINE, LATE_METRICS, LATE_UNKNOWN } from '../../results/late'
import { drawn, resetCharts } from '../../results/plotting'
import { type Route, json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const COMPARE = 'POST /api/v1/runs/compare'
const DATES = ['2026-10-19', '2026-10-20', '2026-10-21', '2026-10-22', '2026-10-23', '2026-10-26']
const REPLY = {
  runs: [
    { run_id: 'r1', name: 'straddle', view: 'base', metrics: metrics(-346903, 13) },
    { run_id: 'r2', name: 'strangle', view: 'a2', metrics: metrics(120000, 9) },
  ],
  dates: DATES,
  daily: {
    r1: [100, -50, null, 200, 300, -100],
    r2: [200, -100, 50, 400, 600, -200],
  },
}
const SLIPPED = {
  slippage_pct_ppb: 5000000,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}

function runRoutes(): Record<string, Route> {
  return {
    'GET /api/v1/auth/me': signedIn(),
    'GET /api/v1/runs/r1': json({ ...DETAIL, name: 'straddle' }),
    'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', name: 'strangle', current_adjustment_id: 'a2' }),
    'GET /api/v1/runs/r1/adjustments': json({ current_adjustment_id: null, items: [] }),
    'GET /api/v1/runs/r2/adjustments': json({
      current_adjustment_id: 'a2',
      items: [{ adjustment_id: 'a2', settings: SLIPPED, created_ts: 0, created_by: 'ann', metrics: metrics(0, 1), analysis_status: 'done' }],
    }),
  }
}

describe('the compare page', () => {
  beforeEach(resetCharts)

  it('takes at most six distinct runs from the query', () => {
    expect(compareIds('a, b,a,,c')).toEqual({ ids: ['a', 'b', 'c'], leftOut: 0 })
    expect(compareIds('a,b,c,d,e,f,g,h')).toEqual({ ids: ['a', 'b', 'c', 'd', 'e', 'f'], leftOut: 2 })
    expect(compareIds(undefined)).toEqual({ ids: [], leftOut: 0 })
  })

  it('asks for two runs at least', async () => {
    renderAt('/compare?runs=r1', { 'GET /api/v1/auth/me': signedIn() })
    expect(await screen.findByText(/Compare needs at least two runs/)).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'the run list' })).toHaveAttribute('href', '/runs')
  })

  it('says how many runs it left out past six', async () => {
    renderAt('/compare?runs=a,b,c,d,e,f,g', { 'GET /api/v1/auth/me': signedIn() })
    expect(await screen.findByText('Compare holds six runs: 1 left out.')).toBeInTheDocument()
  })

  it('shows the headline metrics side by side, each run under its view', async () => {
    const { sent } = renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json(REPLY) })
    const table = await screen.findByRole('table', { name: 'Headline metrics' })
    expect(within(table).getAllByRole('columnheader').map((header) => header.textContent)).toEqual([
      'Metric',
      'straddle, base view',
      'strangle, an adjustment',
    ])
    const net = within(table).getByRole('row', { name: /^Net P&L/ })
    expect(within(net).getAllByRole('cell').map((cell) => cell.textContent)).toEqual(['Net P&L', '-₹3,469.03', '₹1,200.00'])
    const trades = within(table).getByRole('row', { name: /^Trades/ })
    expect(within(trades).getAllByRole('cell').map((cell) => cell.textContent)).toEqual([
      'Trades',
      '13 positions, 26 legs',
      '9 positions, 18 legs',
    ])
    const rate = within(table).getByRole('row', { name: /^Win rate/ })
    expect(within(rate).getAllByRole('cell').map((cell) => cell.textContent)).toEqual([
      'Win rate',
      '69.2%by position',
      '69.2%by position',
    ])
    const sharpe = within(table).getByRole('row', { name: /^Sharpe/ })
    expect(within(sharpe).getAllByRole('cell').map((cell) => cell.textContent)).toEqual(['Sharpe', '', ''])
    expect(sent.find((each) => each.method === 'POST')).toMatchObject({ csrf: 'the-csrf', body: { run_ids: ['r1', 'r2'] } })
  })

  it('names why a number of a run is unknown under it', async () => {
    const late = { run_id: 'r2', name: 'strangle', view: 'a2', metrics: LATE_METRICS, unknown: LATE_UNKNOWN }
    renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json({ ...REPLY, runs: [REPLY.runs[0], late] }) })
    const table = await screen.findByRole('table', { name: 'Headline metrics' })
    const net = within(table).getByRole('row', { name: /^Net P&L/ })
    expect(within(net).getAllByRole('cell').map((cell) => cell.textContent)).toEqual([
      'Net P&L',
      '-₹3,469.03',
      `unknown${LATE_LINE}`,
    ])
  })

  it('overlays the equity curves, a gap a break', async () => {
    renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json(REPLY) })
    expect(await screen.findByRole('img', { name: 'Equity curves' })).toBeInTheDocument()
    expect(drawn.at(-1)?.figure.data).toMatchObject([
      { type: 'scatter', name: 'straddle', x: DATES, y: [1, 0.5, null, 2.5, 5.5, 4.5] },
      { type: 'scatter', name: 'strangle', y: [2, 1, 1.5, 5.5, 11.5, 9.5] },
    ])
    expect(compareFigure({ ...REPLY, runs: [] }, THEME).data).toEqual([])
  })

  it('carries the equity flat through a day the view filters out', async () => {
    renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json({ ...REPLY, filtered: { r1: ['2026-10-21'], r2: [] } }) })
    expect(await screen.findByRole('img', { name: 'Equity curves' })).toBeInTheDocument()
    expect(drawn.at(-1)?.figure.data).toMatchObject([
      { name: 'straddle', y: [1, 0.5, 0.5, 2.5, 5.5, 4.5] },
      { name: 'strangle', y: [2, 1, 1.5, 5.5, 11.5, 9.5] },
    ])
  })

  it('computes the correlation in the browser when the server sends none, naming its shared days', async () => {
    renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json(REPLY) })
    const table = await screen.findByRole('table', { name: 'Daily P&L correlation' })
    expect(within(table).getAllByRole('cell').map((cell) => cell.textContent)).toEqual(['straddle and strangle', '1.00', '5'])
  })

  it("shows the server's correlation when it sends one", async () => {
    const pair = { run_a: 'r1', run_b: 'r2', value: 0.42, n: 61 }
    renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json({ ...REPLY, correlations: [pair] }) })
    const table = await screen.findByRole('table', { name: 'Daily P&L correlation' })
    expect(within(table).getAllByRole('cell').map((cell) => cell.textContent)).toEqual(['straddle and strangle', '0.42', '61'])
  })

  it('says a pair has too few shared days rather than showing a number', async () => {
    const few = { ...REPLY, daily: { r1: [100, -50, 7, null, null, null], r2: [null, null, 5, 400, 600, -200] } }
    renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json(few) })
    const table = await screen.findByRole('table', { name: 'Daily P&L correlation' })
    expect(within(table).getAllByRole('cell').map((cell) => cell.textContent)).toEqual([
      'straddle and strangle',
      'too few shared days',
      '1',
    ])
  })

  it('says so when the server has no number for a pair, and when a run never moves', async () => {
    const pair = { run_a: 'r1', run_b: 'r2', value: null, n: 2 }
    renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json({ ...REPLY, correlations: [pair] }) })
    const table = await screen.findByRole('table', { name: 'Daily P&L correlation' })
    expect(within(table).getByRole('cell', { name: 'too few shared days' })).toBeInTheDocument()
    expect(correlation([1, 1, 1, 1, 1], [1, 2, 3, 4, 5])).toEqual({ value: null, n: 5 })
    expect(correlation([1, 2, 3, 4, 5], [5, 4, 3, 2, 1])).toEqual({ value: -1, n: 5 })
    expect(MIN_SHARED_DAYS).toBe(5)
  })

  it('asks again under the adjustment chosen for a run', async () => {
    const { sent } = renderAt('/compare?runs=r1,r2', { ...runRoutes(), [COMPARE]: json(REPLY) })
    await screen.findByRole('table', { name: 'Headline metrics' })
    const chooser = await screen.findByLabelText('strangle')
    await within(chooser).findByRole('option', { name: 'slippage 0.5%; no VIX rule; every DTE; every weekday' })
    expect(chooser).toHaveValue('a2')
    await userEvent.selectOptions(chooser, 'base')
    await waitFor(() =>
      expect(sent.filter((each) => each.method === 'POST').at(-1)?.body).toEqual({
        run_ids: ['r1', 'r2'],
        adjustments: { r2: 'base' },
      }),
    )
  })

  it('shows the refusal when the server finds nothing to compare', async () => {
    renderAt('/compare?runs=r1,r2', runRoutes())
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
  })

  it('shows a refusal', async () => {
    renderAt('/compare?runs=r1,r2', {
      ...runRoutes(),
      [COMPARE]: json({ error: { code: 'validation_failed', message: 'at most six runs' } }, 400),
    })
    expect(await screen.findByText(/at most six runs/)).toBeInTheDocument()
  })

  it('picks the runs on its own page: adds a finished run and takes one away', async () => {
    const { router } = renderAt('/compare?runs=r1', {
      ...runRoutes(),
      'GET /api/v1/runs?limit=500': json({
        items: [
          { ...listed('r1'), status: 'done' },
          { ...listed('r2'), status: 'done' },
          { ...listed('r3'), status: 'running' },
        ],
        next_cursor: null,
        total: 3,
      }),
    })
    const picker = await screen.findByRole('group', { name: 'The runs compared' })
    const add = within(picker).getByLabelText('Add a run')
    await waitFor(() => expect(within(add).getAllByRole('option').map((option) => option.textContent)).toEqual(['choose a finished run', 'run r2']))
    await userEvent.selectOptions(add, 'r2')
    await waitFor(() => expect(router.state.location.search).toEqual({ runs: 'r1,r2' }))
    await userEvent.click(within(picker).getByRole('button', { name: 'Remove run r1' }))
    await waitFor(() => expect(router.state.location.search).toEqual({ runs: 'r2' }))
  })

  it('names each run picked by its name, a shared one too, and a removed one as removed, never by its id', async () => {
    renderAt('/compare?runs=r1,r2,gone', {
      ...runRoutes(),
      'GET /api/v1/runs?limit=500': json({ items: [], next_cursor: null, total: 0 }),
      [COMPARE]: json(REPLY),
    })
    const picker = await screen.findByRole('group', { name: 'The runs compared' })
    await waitFor(() =>
      expect(within(picker).getAllByRole('button', { name: /^Remove / }).map((each) => each.getAttribute('aria-label'))).toEqual([
        'Remove straddle',
        'Remove strangle',
        'Remove a run since removed',
      ]),
    )
    await screen.findByRole('table', { name: 'Headline metrics' })
    expect(screen.queryByText(/\bgone\b/)).not.toBeInTheDocument()
    expect(screen.queryByText(/\br1\b/)).not.toBeInTheDocument()
  })
})

function listed(id: string) {
  return {
    id,
    name: `run ${id}`,
    strategy: { id: 's1', name: 'straddle', version: 1 },
    date_from: '2026-10-19',
    date_to: '2026-10-28',
    days_done: 7,
    days_total: 7,
    metrics: null,
  }
}
