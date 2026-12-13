import { screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DETAIL, metrics } from '../../results/fixtures'
import { drawn, resetCharts } from '../../results/plotting'
import { type Route, json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const PATH = '/compare?runs=r1,r2'
const SECONDS = 'straddle, 2026-07-27 to 2026-10-28, per second'
const MINUTES = 'straddle, 2026-07-27 to 2026-10-28, 5m candles'
const REPLY = {
  runs: [
    { run_id: 'r1', name: SECONDS, view: 'base', metrics: metrics(1000, 3) },
    { run_id: 'r2', name: MINUTES, view: 'base', metrics: metrics(800, 4) },
  ],
  dates: ['2026-07-27', '2026-07-28', '2026-10-28'],
  daily: { r1: [null, null, 1000], r2: [300, -100, 600] },
  only_in: { r1: [], r2: ['2026-07-27', '2026-07-28'] },
}

function routes(second: Route): Record<string, Route> {
  return {
    'GET /api/v1/auth/me': signedIn(),
    'GET /api/v1/runs/r1': json({ ...DETAIL, name: SECONDS }),
    'GET /api/v1/runs/r2': second,
    'GET /api/v1/runs/r1/adjustments': json({ current_adjustment_id: null, items: [] }),
    'GET /api/v1/runs/r2/adjustments': json({ current_adjustment_id: null, items: [] }),
    'POST /api/v1/runs/compare': json(REPLY),
  }
}

describe('a seconds run and a minutes run compared', () => {
  beforeEach(resetCharts)

  it('waits for a run still queued, and reads the comparison once it is done', async () => {
    let status = 'queued'
    const { sent } = renderAt(PATH, routes(() => Response.json({ ...DETAIL, id: 'r2', name: MINUTES, status })))
    expect(
      await screen.findByText(`Waiting for ${MINUTES}: queued. The comparison is read once every run has finished.`),
    ).toBeInTheDocument()
    expect(sent.filter((each) => each.path === '/api/v1/runs/compare')).toEqual([])
    status = 'done'
    expect(await screen.findByRole('table', { name: 'Headline metrics' }, { timeout: 5_000 })).toBeInTheDocument()
    expect(screen.queryByText(/^Waiting for/)).not.toBeInTheDocument()
    expect(sent.filter((each) => each.path === '/api/v1/runs/compare')).toHaveLength(1)
    expect(drawn.length).toBeGreaterThan(0)
  })

  it('names the days only one run holds', async () => {
    renderAt(PATH, routes(json({ ...DETAIL, id: 'r2', name: MINUTES })))
    expect(await screen.findByRole('heading', { name: 'Days only one run holds' })).toBeInTheDocument()
    expect(screen.getByText(`Only ${MINUTES}: 2 days: 2026-07-27, 2026-07-28`)).toBeInTheDocument()
    expect(screen.queryByText(new RegExp(`^Only ${SECONDS}`))).not.toBeInTheDocument()
  })

  it('shows no such card when both runs hold the same days', async () => {
    renderAt(PATH, { ...routes(json({ ...DETAIL, id: 'r2', name: MINUTES })), 'POST /api/v1/runs/compare': json({ ...REPLY, only_in: { r1: [], r2: [] } }) })
    await screen.findByRole('table', { name: 'Headline metrics' })
    expect(screen.queryByRole('heading', { name: 'Days only one run holds' })).not.toBeInTheDocument()
  })
})
