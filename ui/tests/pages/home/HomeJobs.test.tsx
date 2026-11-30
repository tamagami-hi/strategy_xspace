import { act, screen, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { FakeEventSource } from '../../support/fakeEventSource'
import { json } from '../admin/serve'
import { MANY, everyJobRoutes, finishedJobs, pathOf } from '../jobs/manyJobs'
import { ACTIVE_JOBS_PATH, FINISHED_JOBS_PATH, job, jobsRead, page } from '../runs/fixtures'
import { renderHome } from './homeFixtures'

const ACTIVE = [job('r', { status: 'running' }), job('q1', {}), job('q2', {})]
const FINISHED_PAGE = 4
const SETTLED_MS = 1_500
const EVENT_WITHIN_MS = 3_000
const BOTH = [ACTIVE_JOBS_PATH, FINISHED_JOBS_PATH].map(pathOf).toSorted()

function renderWithMany(active: typeof ACTIVE) {
  const finished = finishedJobs(FINISHED_PAGE)
  return renderHome({
    ...everyJobRoutes(active),
    [ACTIVE_JOBS_PATH]: json(page(active)),
    [FINISHED_JOBS_PATH]: json({ items: finished, next_cursor: 'more', total: MANY - active.length }),
  })
}

describe("the home's jobs, with 150 of them", () => {
  it('reads one page of the running and queued and one of the four that finished last, and no more', async () => {
    const { sent } = renderWithMany(ACTIVE)
    expect(await screen.findByRole('list', { name: 'Running and queued' })).toBeInTheDocument()
    expect(await screen.findByRole('list', { name: 'Finished lately' })).toBeInTheDocument()
    expect(jobsRead(sent).toSorted()).toEqual(BOTH)
  })

  it('reads each of the two once more for one event of the job stream', async () => {
    const { sent } = renderWithMany([])
    expect(await screen.findByRole('list', { name: 'Finished lately' })).toBeInTheDocument()
    await waitFor(() => expect(FakeEventSource.opened.length).toBe(1))
    await waitFor(() => expect(jobsRead(sent)).toHaveLength(2))
    act(() => FakeEventSource.opened[0].send('job', { job_id: 'f1', status: 'done' }))
    await waitFor(() => expect(jobsRead(sent).length).toBeGreaterThan(2), { timeout: EVENT_WITHIN_MS })
    await new Promise((settled) => setTimeout(settled, SETTLED_MS))
    expect(jobsRead(sent).toSorted()).toEqual([...BOTH, ...BOTH].toSorted())
  })
})
