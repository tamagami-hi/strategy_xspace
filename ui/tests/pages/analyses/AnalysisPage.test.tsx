import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { drawn } from '../../results/plotting'
import { DETAIL } from '../../results/fixtures'
import { LATE_LINE, LATE_METRICS, LATE_UNKNOWN } from '../../results/late'
import { json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const ANALYSIS = '/api/v1/analyses/an1'
const BASE = {
  id: 'an1',
  status: 'done',
  kind: 'monte_carlo',
  subject_kind: 'run',
  subject_ids: ['r1'],
  adjustment_id: 'a1',
  parameters: {},
  seed: '42',
  starts_after_ts: null,
  summary: null,
  figures: ['fan'],
  tables: ['paths'],
}
const ROUTES = {
  'GET /api/v1/auth/me': signedIn(),
  [`GET ${ANALYSIS}`]: json(BASE),
  [`GET ${ANALYSIS}/report`]: json({
    status: 'complete',
    items: { 'mc.final': { value: 2, n: 61, ci: [1, 3], method: 'resampled', seed: '42', unit: 'ratio' } },
    failed: [],
    missing: {},
  }),
  [`GET ${ANALYSIS}/figures/fan`]: json({ data: [{ type: 'scatter' }] }),
  'GET /api/v1/runs/r1': json({ ...DETAIL, id: 'r1', name: 'the October straddle' }),
  'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', name: 'the November straddle' }),
  'GET /api/v1/runs/r1/metrics?adjustment=a1': json({ view: 'a1', metrics: LATE_METRICS }),
}

describe('the analysis page', () => {
  it('names its kind and its subject, keeps the seed out of its subtitle, and draws it', async () => {
    renderAt('/analyses/an1', ROUTES)
    expect(await screen.findByRole('heading', { name: 'Analysis: Monte Carlo' })).toBeInTheDocument()
    expect(await screen.findByRole('link', { name: 'the October straddle' })).toHaveAttribute('href', '/runs/r1')
    expect(screen.getByText('Of an adjustment')).toBeInTheDocument()
    expect(screen.queryByText(/seed/)).not.toBeInTheDocument()
    expect(await screen.findByRole('table', { name: 'The analysis in numbers' })).toBeInTheDocument()
    expect(await screen.findByRole('img', { name: 'fan' })).toBeInTheDocument()
    expect(drawn.at(-1)?.figure).toEqual({ data: [{ type: 'scatter' }] })
  })

  it('names each of its tables readably and opens it on a press, reading it only then', async () => {
    const rows = [
      { atm_iv_rank: null, date: '2026-07-23', net_pnl: 123456, risk_free_rate_id: 3, vix_rank: 0.25 },
      { atm_iv_rank: 0.5, date: '2026-07-24', net_pnl: -100, risk_free_rate_id: 3, vix_rank: 1 },
    ]
    const { sent } = renderAt('/analyses/an1', {
      ...ROUTES,
      [`GET ${ANALYSIS}`]: json({ ...BASE, tables: ['options_rank', 'regimes_hmm_conditional'] }),
      [`GET ${ANALYSIS}/tables/options_rank`]: json({ name: 'options_rank', rows }),
    })
    const tables = await screen.findByRole('region', { name: 'Tables' })
    expect(within(tables).getAllByRole('button').map((button) => button.textContent)).toEqual([
      'How high volatility stood, day by day',
      'Results by kind of market (hidden Markov)',
    ])
    expect(sent.some((each) => each.path.includes('/tables/'))).toBe(false)
    const opener = within(tables).getByRole('button', { name: 'How high volatility stood, day by day' })
    expect(opener).toHaveAttribute('aria-expanded', 'false')
    await userEvent.click(opener)
    expect(opener).toHaveAttribute('aria-expanded', 'true')
    const table = await within(tables).findByRole('table', { name: 'How high volatility stood, day by day' })
    expect(within(table).getAllByRole('columnheader').map((header) => header.textContent)).toEqual([
      'Date',
      'At-the-money option volatility rank',
      'Net profit',
      'India VIX rank',
    ])
    const [, first, second] = within(table).getAllByRole('row')
    const cells = (row: HTMLElement) => within(row).getAllByRole('cell').map((cell) => cell.textContent)
    expect(cells(first)).toEqual(['2026-07-23', 'unknown', '₹1,234.56', '25%'])
    expect(cells(second)).toEqual(['2026-07-24', '50%', '-₹1.00', '100%'])
  })

  it('says a table that could not be read, in its place', async () => {
    renderAt('/analyses/an1', {
      ...ROUTES,
      [`GET ${ANALYSIS}/tables/paths`]: json({ error: { code: 'internal', message: 'the file is gone' } }, 500),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Paths' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The table could not be read: the file is gone')
  })

  it('says above the report what its numbers leave out', async () => {
    const said = '3 of 12 trials have positions left out: an exit had no price'
    const report = { status: 'complete', scope: { left_out: said }, items: {}, failed: [], missing: {} }
    renderAt('/analyses/an1', { ...ROUTES, [`GET ${ANALYSIS}/report`]: json(report) })
    expect(await screen.findByText(said)).toBeInTheDocument()
  })

  it("says above the report what is unknown in its run's view and why, so a day of unknown P&L can be understood", async () => {
    renderAt('/analyses/an1', {
      ...ROUTES,
      'GET /api/v1/runs/r1/metrics?adjustment=a1': json({ view: 'a1', metrics: LATE_METRICS, unknown: LATE_UNKNOWN }),
    })
    expect(
      await screen.findByText(`Unknown in this view, with every number that needs it: ${LATE_LINE}`),
    ).toBeInTheDocument()
  })

  it('says nothing of the kind when all of the view is known', async () => {
    renderAt('/analyses/an1', {
      ...ROUTES,
      'GET /api/v1/runs/r1/metrics?adjustment=a1': json({ view: 'a1', metrics: LATE_METRICS, unknown: { causes: [], metrics: {} } }),
    })
    expect(await screen.findByRole('table', { name: 'The analysis in numbers' })).toBeInTheDocument()
    expect(screen.queryByText(/Unknown in this view/)).not.toBeInTheDocument()
  })

  it('says it is queued, with when it starts, and of the base view', async () => {
    const close = Date.parse('2026-10-19T15:40:00+05:30')
    renderAt('/analyses/an1', {
      ...ROUTES,
      [`GET ${ANALYSIS}`]: json({ ...BASE, status: 'queued', adjustment_id: null, seed: null, starts_after_ts: close, figures: [], tables: [] }),
    })
    expect(await screen.findByText('analysis queued, starts after 15:40')).toBeInTheDocument()
    expect(await screen.findByText('Of the base view')).toBeInTheDocument()
  })

  it("holds its header until the subject's name is read, so the header keeps one shape", async () => {
    let answer: (named: Response) => void = () => undefined
    const named = new Promise<Response>((resolve) => {
      answer = resolve
    })
    renderAt('/analyses/an1', { ...ROUTES, 'GET /api/v1/runs/r1': (() => named) as never })
    expect(await screen.findByRole('table', { name: 'The analysis in numbers' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Reading the analysis…' })).toBeInTheDocument()
    expect(screen.queryByText('Of an adjustment')).not.toBeInTheDocument()
    answer(Response.json({ ...DETAIL, id: 'r1', name: 'the October straddle' }))
    expect(await screen.findByRole('link', { name: 'the October straddle' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Analysis: Monte Carlo' })).toBeInTheDocument()
  })

  it('links a sweep to its own page', async () => {
    renderAt('/analyses/an1', {
      ...ROUTES,
      [`GET ${ANALYSIS}`]: json({ ...BASE, subject_kind: 'sweep', subject_ids: ['s1'], figures: [] }),
      'GET /api/v1/sweeps/s1': json({ id: 's1', status: 'done', strategy: { id: 'st', name: 'straddle', version: 2 }, run_fields: { name: '' } }),
    })
    expect(await screen.findByRole('link', { name: 'straddle, version 2' })).toHaveAttribute('href', '/sweeps/s1')
  })

  it("links a comparison's two runs, each on its own, under its base view", async () => {
    renderAt('/analyses/an1', {
      ...ROUTES,
      [`GET ${ANALYSIS}`]: json({ ...BASE, kind: 'full', subject_kind: 'compare', subject_ids: ['r1', 'r2'], adjustment_id: null, figures: [], tables: [] }),
    })
    expect(await screen.findByRole('link', { name: 'the October straddle' })).toHaveAttribute('href', '/runs/r1')
    expect(await screen.findByRole('link', { name: 'the November straddle' })).toHaveAttribute('href', '/runs/r2')
    expect(screen.getByRole('link', { name: 'the October straddle' }).closest('span')).toHaveTextContent(
      'Runs the October straddle and the November straddle',
    )
    expect(screen.getByText("Of each run's base view")).toBeInTheDocument()
  })

  it('says when the analysis cannot be read', async () => {
    renderAt('/analyses/an1', {
      'GET /api/v1/auth/me': signedIn(),
      [`GET ${ANALYSIS}`]: json({ error: { code: 'internal', message: 'the database is unavailable' } }, 500),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the database is unavailable')
  })

  it('offers no second attempt here, where a grantee may be reading: the owner asks on the run', async () => {
    renderAt('/analyses/an1', {
      ...ROUTES,
      [`GET ${ANALYSIS}`]: json({ ...BASE, status: 'failed', summary: { error: 'the worker stopped' } }),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the worker stopped')
    expect(screen.queryByRole('button', { name: 'Analyse again' })).not.toBeInTheDocument()
  })
})
