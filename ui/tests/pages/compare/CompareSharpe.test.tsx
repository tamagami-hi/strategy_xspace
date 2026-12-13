import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DETAIL, metrics } from '../../results/fixtures'
import { resetCharts } from '../../results/plotting'
import { type Route, changes, json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const PATH = '/compare?runs=r1,r2'
const ANALYSES = 'POST /api/v1/analyses'
const ANALYSIS = 'GET /api/v1/analyses/c1'
const CLOSE = Date.UTC(2026, 9, 30, 10, 10)
const ACTION = { name: 'Compare their Sharpe ratios' }
const SECTION = { name: 'The Sharpe ratios compared' }
const NAME = 'compared_sharpe.difference'
const UNIT = "daily Sharpe ratio, the first run's less the second's"
const METHOD = 'block bootstrap over the days both runs share'
const REPLY = {
  runs: [
    { run_id: 'r1', name: 'straddle', view: 'base', metrics: metrics(-346903, 13) },
    { run_id: 'r2', name: 'strangle', view: 'base', metrics: metrics(120000, 9) },
  ],
  dates: ['2026-10-19'],
  daily: { r1: [100], r2: [200] },
}

function routes(patch: Record<string, Route> = {}): Record<string, Route> {
  return {
    'GET /api/v1/auth/me': signedIn(),
    'GET /api/v1/runs/r1': json({ ...DETAIL, name: 'straddle' }),
    'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', name: 'strangle' }),
    'GET /api/v1/runs/r1/adjustments': json({ current_adjustment_id: null, items: [] }),
    'GET /api/v1/runs/r2/adjustments': json({ current_adjustment_id: null, items: [] }),
    'GET /api/v1/runs/r1/shares': json({ items: [] }),
    'GET /api/v1/runs/r2/shares': json({ items: [] }),
    'POST /api/v1/runs/compare': json(REPLY),
    ...patch,
  }
}

function analysis(status: string, patch: object = {}) {
  return json({
    id: 'c1',
    status,
    kind: 'full',
    subject_kind: 'compare',
    subject_ids: ['r1', 'r2'],
    adjustment_id: null,
    parameters: {},
    seed: '7',
    starts_after_ts: null,
    summary: null,
    figures: [],
    tables: [],
    ...patch,
  })
}

function finished(item: object) {
  return {
    [ANALYSES]: json({ analysis_id: 'c1', job_id: 'j1', starts_after_ts: null }, 202),
    [ANALYSIS]: analysis('done'),
    [`${ANALYSIS}/report`]: json({ status: 'complete', items: { [NAME]: item }, failed: [], missing: {} }),
  }
}

async function asked(patch: Record<string, Route>) {
  const rendered = renderAt(PATH, routes(patch))
  const section = await screen.findByRole('region', SECTION)
  await userEvent.click(within(section).getByRole('button', ACTION))
  return { ...rendered, section }
}

async function differenceRow(section: HTMLElement) {
  const table = await within(section).findByRole('table', { name: 'The analysis in numbers' })
  return within(within(table).getByRole('row', { name: new RegExp(`^${NAME}`) })).getAllByRole('cell').map((cell) => cell.textContent)
}

describe('comparing two Sharpe ratios', () => {
  beforeEach(resetCharts)

  it('asks for the runs in the order shown, says their order and that each is under its base view', async () => {
    const { sent, section } = await asked(finished({ value: 0.25, n: 61, ci: null, method: METHOD, params: {}, seed: '7', unit: UNIT }))
    expect(section).toHaveTextContent('The daily Sharpe ratio of straddle (version 1) less that of strangle (version 1), over the days they share, each under its base view')
    await differenceRow(section)
    expect(changes(sent).filter((each) => each.path === '/api/v1/analyses')).toEqual([
      {
        method: 'POST',
        path: '/api/v1/analyses',
        csrf: 'the-csrf',
        body: { subject_kind: 'compare', subject_ids: ['r1', 'r2'], kind: 'full', parameters: {} },
      },
    ])
    expect(within(section).queryByRole('button', ACTION)).not.toBeInTheDocument()
    expect(within(section).getByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/c1')
  })

  it('reads the difference with its days, its interval, its p-value and how to read it, and calls nothing passed', async () => {
    const params = { p_value: 0.4128, reading: 'at this length no significant difference is the expected outcome', label: 'Sharpe of P&L: no risk-free rate deducted' }
    const { section } = await asked(finished({ value: 0.25, n: 61, ci: [-0.1, 0.6], method: METHOD, params, seed: '7', unit: UNIT }))
    const row = await differenceRow(section)
    expect(row.slice(0, 4)).toEqual([NAME, `0.25 ${UNIT}`, '61', `-0.1 to 0.6 ${UNIT}`])
    expect(row[4]).toBe(`${METHOD}; p-value 0.4128; ${params.reading}; ${params.label}`)
    expect(section).not.toHaveTextContent(/passed|significant at/i)
  })

  it('says an unknown difference is unknown, with its reason', async () => {
    const params = { reason: 'the two runs made the same days' }
    const { section } = await asked(finished({ value: null, n: 7, ci: null, method: METHOD, params, seed: null, unit: UNIT }))
    expect((await differenceRow(section))[1]).toBe('unknown: the two runs made the same days')
  })

  it('says a difference needs capital when a run has none', async () => {
    const { section } = await asked(finished({ value: null, n: 0, ci: null, method: METHOD, params: {}, seed: null, needs: 'capital', unit: UNIT }))
    expect((await differenceRow(section))[1]).toBe('needs capital')
  })

  it('says it is queued, with when it starts', async () => {
    const { section } = await asked({
      [ANALYSES]: json({ analysis_id: 'c1', job_id: 'j1', starts_after_ts: CLOSE }, 202),
      [ANALYSIS]: analysis('queued', { starts_after_ts: CLOSE }),
    })
    expect(await within(section).findByText('analysis queued, starts after 15:40')).toBeInTheDocument()
  })

  it('names each version, so two runs of one name can be told apart', async () => {
    const strategy = { ...DETAIL.strategy, version: 2 }
    renderAt(PATH, routes({ 'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', name: 'straddle', strategy }) }))
    expect(await screen.findByRole('region', SECTION)).toHaveTextContent('The daily Sharpe ratio of straddle (version 1) less that of straddle (version 2)')
  })

  it('shows a read that failed, not "queued", and follows the analysis once it reads again', async () => {
    let reads = 0
    const { section } = await asked({
      [ANALYSES]: json({ analysis_id: 'c1', job_id: 'j1', starts_after_ts: null }, 202),
      [ANALYSIS]: (body) => (reads++ === 0 ? json({ error: { code: 'internal', message: 'the read failed' } }, 500) : analysis('running'))(body),
    })
    expect(await within(section).findByRole('alert')).toHaveTextContent('The analysis could not be read: the read failed')
    expect(section).not.toHaveTextContent('analysis queued')
    expect(await within(section).findByText('analysis running', {}, { timeout: 4_000 })).toBeInTheDocument()
    expect(within(section).queryByRole('alert')).not.toBeInTheDocument()
  })

  it('analyses a failed comparison again, and follows the new analysis', async () => {
    let posts = 0
    const { section, sent } = await asked({
      [ANALYSES]: (body) => json({ analysis_id: posts++ === 0 ? 'c1' : 'c2', job_id: 'j1', starts_after_ts: null }, 202)(body),
      [ANALYSIS]: analysis('failed', { summary: { error: 'the child passed its memory limit' } }),
      'GET /api/v1/analyses/c2': analysis('running', { id: 'c2' }),
    })
    expect(await within(section).findByRole('alert')).toHaveTextContent('the child passed its memory limit')
    await userEvent.click(within(section).getByRole('button', { name: 'Analyse again' }))
    expect(await within(section).findByText('analysis running')).toBeInTheDocument()
    expect(within(section).getByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/c2')
    expect(changes(sent).filter((each) => each.path === '/api/v1/analyses')).toHaveLength(2)
  })

  it("drops one pair's analysis when the pair changes in place", async () => {
    const { router, client, section } = await asked({
      ...finished({ value: 0.25, n: 61, ci: null, method: METHOD, params: {}, seed: '7', unit: UNIT }),
      'GET /api/v1/runs/r3': json({ ...DETAIL, id: 'r3', name: 'third' }),
      'GET /api/v1/runs/r3/adjustments': json({ current_adjustment_id: null, items: [] }),
      'GET /api/v1/runs/r3/shares': json({ items: [] }),
    })
    await differenceRow(section)
    client.setQueryData(['runs', 'r3'], { ...DETAIL, id: 'r3', name: 'third' })
    await act(async () => {
      await router.navigate({ to: '/compare', search: { runs: 'r1,r3' } })
    })
    await waitFor(() => expect(screen.getByRole('region', SECTION)).toHaveTextContent('less that of third'))
    const after = screen.getByRole('region', SECTION)
    expect(within(after).queryByRole('link', { name: 'Open this analysis' })).not.toBeInTheDocument()
    expect(within(after).getByRole('button', ACTION)).toBeEnabled()
  })

  it('says why the comparison failed', async () => {
    const { section } = await asked({
      [ANALYSES]: json({ analysis_id: 'c1', job_id: 'j1', starts_after_ts: null }, 202),
      [ANALYSIS]: analysis('failed', { summary: { error: 'the worker stopped' } }),
    })
    expect(await within(section).findByRole('alert')).toHaveTextContent('the worker stopped')
  })

  it('shows a refusal, and leaves the action to try again', async () => {
    const { section } = await asked({ [ANALYSES]: json({ error: { code: 'conflict', message: 'a run is analysed once it is done' } }, 409) })
    expect(await within(section).findByRole('alert')).toHaveTextContent('a run is analysed once it is done')
    expect(within(section).getByRole('button', ACTION)).toBeEnabled()
  })

  it('is offered for two runs only', async () => {
    renderAt('/compare?runs=r1,r2,r3', {
      ...routes(),
      'GET /api/v1/runs/r3': json({ ...DETAIL, id: 'r3', name: 'third' }),
      'GET /api/v1/runs/r3/adjustments': json({ current_adjustment_id: null, items: [] }),
    })
    await screen.findByRole('table', { name: 'Headline metrics' })
    expect(screen.queryByRole('button', ACTION)).not.toBeInTheDocument()
  })

  it('is not offered on a run shared with the user', async () => {
    renderAt(PATH, routes({ 'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', name: 'strangle', shared_by: 'bob' }) }))
    await screen.findByRole('table', { name: 'Headline metrics' })
    expect(screen.queryByRole('button', ACTION)).not.toBeInTheDocument()
  })

  it("is not offered to an admin reading another user's run", async () => {
    renderAt(PATH, routes({
      'GET /api/v1/auth/me': signedIn('admin'),
      'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', name: 'strangle', owner: { username: 'ben' } }),
      'GET /api/v1/runs/r2/shares': json({ error: { code: 'not_found', message: 'not found' } }, 404),
    }))
    await screen.findByRole('table', { name: 'Headline metrics' })
    await waitFor(() => expect(screen.queryByRole('button', ACTION)).not.toBeInTheDocument())
  })

  it("is offered to an admin on two runs of the admin's own", async () => {
    renderAt(PATH, routes({ 'GET /api/v1/auth/me': signedIn('admin') }))
    expect(await screen.findByRole('button', ACTION)).toBeInTheDocument()
  })

  it('is not offered until both runs are done', async () => {
    renderAt(PATH, routes({ 'GET /api/v1/runs/r2': json({ ...DETAIL, id: 'r2', name: 'strangle', status: 'running' }) }))
    expect(
      await screen.findByText('Waiting for strangle: running. The comparison is read once every run has finished.'),
    ).toBeInTheDocument()
    expect(screen.queryByRole('table', { name: 'Headline metrics' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', ACTION)).not.toBeInTheDocument()
  })
})
