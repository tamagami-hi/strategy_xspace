import type { QueryClient } from '@tanstack/react-query'
import { act, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DETAIL } from '../results/fixtures'
import { resetCharts } from '../results/plotting'
import { RUN, runRoutes } from '../results/serveRun'
import { type Route, json } from './admin/serve'
import { page } from './runs/fixtures'
import { SWEEP } from './sweeps/fixtures'
import { API, PATH, routes as sweepRoutes } from './sweeps/sweepRoutes'
import { renderAt, signedIn } from '../support/routed'

vi.mock('lightweight-charts', async () => (await import('../results/plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('../results/plotting')).fakeFigure())

const NOT_FOUND = json({ error: { code: 'not_found', message: 'not found' } }, 404)
const ANALYSIS = 'GET /api/v1/analyses/an1'
const DONE = {
  id: 'an1',
  status: 'done',
  kind: 'full',
  subject_kind: 'run',
  subject_ids: ['r1'],
  adjustment_id: null,
  parameters: {},
  seed: '1',
  starts_after_ts: null,
  summary: null,
  figures: [],
  tables: [],
}
const LISTS = {
  'GET /api/v1/runs?limit=500': json(page([])),
  'GET /api/v1/sweeps?limit=500': json(page([])),
  'GET /api/v1/analyses?limit=500': json(page([])),
  'GET /api/v1/strategies?limit=500': json(page([])),
}

function switchable(good: Route) {
  let gone = false
  return { route: ((body) => (gone ? NOT_FOUND(body) : good(body))) as Route, goes: () => (gone = true) }
}

async function readAgain(client: QueryClient) {
  await act(() => client.refetchQueries({ type: 'active' }))
}

async function saysGone(what: string, list: string, path: string) {
  expect(await screen.findByRole('heading', { level: 1, name: `This ${what} is not here` })).toBeInTheDocument()
  const main = within(screen.getByRole('main'))
  expect(main.getByRole('alert')).toHaveTextContent('It was removed, or it is not yours to read.')
  expect(screen.queryByText(/not found/)).not.toBeInTheDocument()
  expect(main.getByRole('link', { name: list })).toHaveAttribute('href', path)
}

describe('a page of something that is not there', () => {
  beforeEach(resetCharts)

  it.each([
    ['/runs/r1', 'run', 'All runs', '/runs'],
    ['/sweeps/w1', 'sweep', 'All sweeps', '/sweeps'],
    ['/analyses/an1', 'analysis', 'All analyses', '/analyses'],
    ['/strategies/s1', 'strategy', 'All strategies', '/strategies'],
    ['/strategies/s1/v/2', 'strategy', 'All strategies', '/strategies'],
    ['/runs/new?strategy=s1&version=1', 'strategy', 'All strategies', '/strategies'],
    ['/sweeps/new?strategy=s1&version=1', 'strategy', 'All strategies', '/strategies'],
  ])('%s says so plainly and links back', async (path, what, list, listPath) => {
    renderAt(path, { 'GET /api/v1/auth/me': signedIn(), ...LISTS })
    await saysGone(what, list, listPath)
  })

  it('leads back to its list', async () => {
    const { router } = renderAt('/runs/r1', { 'GET /api/v1/auth/me': signedIn(), ...LISTS })
    await userEvent.click(await screen.findByRole('link', { name: 'All runs' }))
    expect(await screen.findByText('No run yet')).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/runs')
  })

  it('names a version the strategy does not have', async () => {
    renderAt('/runs/new?strategy=s1&version=9', {
      'GET /api/v1/auth/me': signedIn(),
      'GET /api/v1/strategies/s1': json({ id: 's1', name: 'x', latest_version: 1, versions: [{ version: 1, created_ts: 0 }] }),
    })
    await saysGone('version', 'All strategies', '/strategies')
  })

  it('says so of a run removed while it is shown, in place of what was read', async () => {
    const run = switchable(runRoutes()[`GET ${RUN}`])
    const { client } = renderAt('/runs/r1', { ...runRoutes({ [`GET ${RUN}`]: run.route }), ...LISTS })
    await screen.findByRole('heading', { name: 'straddle Oct' })
    run.goes()
    await readAgain(client)
    await saysGone('run', 'All runs', '/runs')
    expect(screen.queryByRole('tab', { name: 'Overview' })).not.toBeInTheDocument()
  })

  it('says so of a sweep and of an analysis removed while they are shown', async () => {
    const sweep = switchable(sweepRoutes()[API])
    const swept = renderAt(PATH, { ...sweepRoutes(), [API]: sweep.route })
    await screen.findByRole('heading', { name: 'Sweep of straddle, version 2' })
    sweep.goes()
    await readAgain(swept.client)
    await saysGone('sweep', 'All sweeps', '/sweeps')
    swept.view.unmount()
    const analysis = switchable(json(DONE))
    const analysed = renderAt('/analyses/an1', { ...runRoutes(), [ANALYSIS]: analysis.route })
    await screen.findByRole('heading', { name: 'Analysis: the full suite' })
    analysis.goes()
    await readAgain(analysed.client)
    await saysGone('analysis', 'All analyses', '/analyses')
  })

  it.each([
    ['run', '/runs/r1', RUN, json({ ...DETAIL, status: 'running' }), { name: 'straddle Oct' }],
    ['sweep', PATH, '/api/v1/sweeps/w1', json({ ...SWEEP, status: 'running' }), { name: 'Sweep of straddle, version 2' }],
    ['analysis', '/analyses/an1', '/api/v1/analyses/an1', json({ ...DONE, status: 'queued' }), { name: 'Analysis: the full suite' }],
  ])('asks no more of a %s that went while it was still going', async (what, path, read, good, heading) => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      const going = switchable(good)
      const { client, sent } = renderAt(path, { ...runRoutes(), ...sweepRoutes(), [`GET ${read}`]: going.route })
      await screen.findByRole('heading', heading)
      going.goes()
      await readAgain(client)
      await saysGone(what, what === 'analysis' ? 'All analyses' : `All ${what}s`, what === 'analysis' ? '/analyses' : `/${what}s`)
      const asked = () => sent.filter((each) => each.path === read).length
      const before = asked()
      await act(() => vi.advanceTimersByTimeAsync(10_000))
      expect(asked()).toBe(before)
    } finally {
      vi.useRealTimers()
    }
  })
})
