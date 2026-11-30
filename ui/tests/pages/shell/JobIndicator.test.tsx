import { act, screen, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { FakeEventSource } from '../../support/fakeEventSource'
import { renderAt, signedIn } from '../../support/routed'
import { json } from '../admin/serve'
import { everyJobRoutes, pathOf } from '../jobs/manyJobs'
import { ACTIVE_JOBS_PATH, STRATEGIES_PATH, job, jobsRead, page } from '../runs/fixtures'

const ACTIVE = [job('r', { status: 'running' }), job('q1', {}), job('q2', {})]
const SETTLED_MS = 1_500
const EVENT_WITHIN_MS = 3_000

function renderIndicator(active: typeof ACTIVE) {
  return renderAt('/strategies', {
    'GET /api/v1/auth/me': signedIn('user'),
    [STRATEGIES_PATH]: json(page([])),
    ...everyJobRoutes(active),
    [ACTIVE_JOBS_PATH]: json(page(active)),
  })
}

describe('the job indicator, with 150 jobs', () => {
  it('reads one page of the running and queued jobs, and no other jobs', async () => {
    const { sent } = renderIndicator(ACTIVE)
    expect(await screen.findByRole('link', { name: '1 running, 2 queued' })).toBeInTheDocument()
    expect(jobsRead(sent)).toEqual([pathOf(ACTIVE_JOBS_PATH)])
  })

  it('reads that page once more for one event of the job stream, and nothing else', async () => {
    const { sent } = renderIndicator([])
    await waitFor(() => expect(FakeEventSource.opened.length).toBe(1))
    await waitFor(() => expect(jobsRead(sent).length).toBeGreaterThan(0))
    act(() => FakeEventSource.opened[0].send('job', { job_id: 'f1', status: 'done' }))
    await waitFor(() => expect(jobsRead(sent).length).toBeGreaterThan(1), { timeout: EVENT_WITHIN_MS })
    await new Promise((settled) => setTimeout(settled, SETTLED_MS))
    expect(jobsRead(sent)).toEqual([pathOf(ACTIVE_JOBS_PATH), pathOf(ACTIVE_JOBS_PATH)])
  })
})
