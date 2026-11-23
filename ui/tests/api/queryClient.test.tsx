import { QueryClientProvider } from '@tanstack/react-query'
import { renderHook, screen, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { useMe } from '../../src/api/queries/admin'
import { useRunToAttach } from '../../src/api/queries/replay'
import { useRun } from '../../src/api/queries/results'
import { appQueryClient } from '../../src/api/queryClient'
import { json, serve } from '../pages/admin/serve'
import { DETAIL } from '../results/fixtures'
import { JOBS_PATH, RUNS_PATH, SHARED_PATH, STRATEGIES_PATH, page, run } from '../pages/runs/fixtures'
import { resetCharts } from '../results/plotting'
import { runRoutes } from '../results/serveRun'
import { renderAt, signedOut } from '../support/routed'

vi.mock('lightweight-charts', async () => (await import('../results/plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('../results/plotting')).fakeFigure())

const SETTLED_MS = 100

function readTwice(sent: { method: string; path: string }[]) {
  const reads = sent.filter((each) => each.method === 'GET').map((each) => each.path)
  return [...new Set(reads.filter((path, at) => reads.indexOf(path) !== at))]
}

function withClient() {
  const client = appQueryClient()
  return ({ children }: { children: ReactNode }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>
}

async function settled() {
  await new Promise((resolve) => setTimeout(resolve, SETTLED_MS))
}

describe("the app's reads", () => {
  beforeEach(resetCharts)

  it('read each thing once while the overview is put together', async () => {
    const { sent } = renderAt(
      '/',
      {
        [JOBS_PATH]: json(page([])),
        [RUNS_PATH]: json(page([run('r1')])),
        [SHARED_PATH]: json(page([])),
        [STRATEGIES_PATH]: json(page([])),
      },
      appQueryClient(),
    )
    expect(await screen.findByRole('region', { name: 'Latest results' })).toBeInTheDocument()
    await settled()
    expect(readTwice(sent)).toEqual([])
  })

  it('read each thing once while a run opens, and again as its tabs open', async () => {
    const { sent } = renderAt('/runs/r1', runRoutes(), appQueryClient())
    await waitFor(() => expect(screen.getByRole('group', { name: 'Net P&L' })).toBeInTheDocument())
    for (const tab of ['Performance', 'Risk', 'Days', 'Statistics']) {
      await userEvent.click(screen.getByRole('tab', { name: tab }))
    }
    await settled()
    expect(readTwice(sent)).toEqual([])
  })

  it('read a run once for its result page and for the replay that attaches it', async () => {
    const sent = serve({ 'GET /api/v1/runs/r1': json(DETAIL) })
    const wrapper = withClient()
    const page = renderHook(() => useRun('r1'), { wrapper })
    await waitFor(() => expect(page.result.current.data).toBeDefined())
    const replay = renderHook(() => useRunToAttach('r1'), { wrapper })
    await waitFor(() => expect(replay.result.current.data?.id).toBe('r1'))
    expect(sent.filter((each) => each.path === '/api/v1/runs/r1')).toHaveLength(1)
  })

  it('read a signed-out session once, however many parts ask', async () => {
    const sent = serve({ 'GET /api/v1/auth/me': signedOut })
    const wrapper = withClient()
    const first = renderHook(() => useMe(), { wrapper })
    await waitFor(() => expect(first.result.current.isError).toBe(true))
    const second = renderHook(() => useMe(), { wrapper })
    await settled()
    expect(second.result.current.isError).toBe(true)
    expect(sent.filter((each) => each.path === '/api/v1/auth/me')).toHaveLength(1)
  })
})
