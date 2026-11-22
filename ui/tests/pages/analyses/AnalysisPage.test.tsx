import { screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { drawn } from '../../results/plotting'
import { DETAIL } from '../../results/fixtures'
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
}

describe('the analysis page', () => {
  it('names its kind, its subject, its seed and its tables, and draws it', async () => {
    renderAt('/analyses/an1', ROUTES)
    expect(await screen.findByRole('heading', { name: 'Analysis: Monte Carlo' })).toBeInTheDocument()
    expect(await screen.findByRole('link', { name: 'the October straddle' })).toHaveAttribute('href', '/runs/r1')
    expect(screen.getByText('Of an adjustment, seed 42')).toBeInTheDocument()
    expect(await screen.findByRole('table', { name: 'The analysis in numbers' })).toBeInTheDocument()
    expect(await screen.findByRole('img', { name: 'fan' })).toBeInTheDocument()
    expect(drawn.at(-1)?.figure).toEqual({ data: [{ type: 'scatter' }] })
    expect(screen.getByText('Tables: paths')).toBeInTheDocument()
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
    expect(screen.queryByText('Of an adjustment, seed 42')).not.toBeInTheDocument()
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
    expect(screen.getByText("Of each run's base view, seed 42")).toBeInTheDocument()
  })

  it('says when the analysis cannot be read', async () => {
    renderAt('/analyses/an1', {
      'GET /api/v1/auth/me': signedIn(),
      [`GET ${ANALYSIS}`]: json({ error: { code: 'not_found', message: 'not found' } }, 404),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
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
