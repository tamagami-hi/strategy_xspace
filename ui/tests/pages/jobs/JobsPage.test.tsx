import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { Job } from '../../../src/api/types'
import { noteOf, progressText } from '../../../src/pages/jobs/JobsPage'
import { changes, json } from '../admin/serve'
import { renderAt } from '../../support/routed'

const CLOSE = Date.UTC(2026, 9, 30, 10, 10)

function job(id: string, patch: Partial<Job>): Job {
  return {
    job_id: id,
    kind: 'builder_run',
    target: { run_id: `run-${id}` },
    status: 'queued',
    progress: null,
    reason: null,
    starts_after_ts: null,
    error: null,
    ...patch,
  }
}

const JOBS = [
  job('1', { starts_after_ts: CLOSE }),
  job('2', { status: 'running', progress: { days_done: 3, days_total: 7 } }),
  job('3', { reason: 'requeued_at_open' }),
  job('4', { status: 'done', progress: { days_total: 7, days_traded: 6 } }),
  job('5', { kind: 'analysis', target: {} }),
  job('6', { status: 'failed', error: 'the run was stopped' }),
]

describe('the jobs list', () => {
  it('shows each job with its progress, a held one with when it starts and one stopped at the open', async () => {
    renderAt('/jobs', { 'GET /api/v1/jobs?limit=100': json({ items: JOBS, next_cursor: null, total: 6 }) })
    await screen.findByRole('row', { name: 'Run running' })
    const rows = screen.getAllByRole('row')
    const cells = rows.map((row) => within(row).queryAllByRole('cell').map((cell) => cell.textContent))
    expect(cells.filter((each) => each.length > 0)).toEqual([
      ['Run', 'The run', 'queued', '', 'starts after 15:40', 'Cancel'],
      ['Run', 'The run', 'running', '3 of 7 days', '', 'Cancel'],
      ['Run', 'The run', 'queued', '', 'requeued at the open', 'Cancel'],
      ['Run', 'Results', 'done', '6 of 7 days traded', '', ''],
      ['Analysis', '', 'queued', '', '', ''],
      ['Run', 'The run', 'failed', '', 'the run was stopped', ''],
    ])
  })

  it('links each run to its result', async () => {
    renderAt('/jobs', { 'GET /api/v1/jobs?limit=100': json({ items: JOBS, next_cursor: null, total: 6 }) })
    expect(await screen.findByRole('link', { name: 'Results' })).toHaveAttribute('href', '/runs/run-4')
  })

  it('cancels a queued run through its run', async () => {
    const { sent } = renderAt('/jobs', {
      'GET /api/v1/jobs?limit=100': json({ items: [JOBS[0]], next_cursor: null, total: 1 }),
      'POST /api/v1/runs/run-1/cancel': json({ run_id: 'run-1', cancelled: true }, 202),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Cancel' }))
    expect(changes(sent)).toEqual([
      { method: 'POST', path: '/api/v1/runs/run-1/cancel', csrf: 'the-csrf', body: undefined },
    ])
  })

  it('says a run waits for registration and shows no progress before its first day', () => {
    expect(noteOf(job('7', { reason: 'awaiting_registration' }))).toBe("waits for the day's registration")
    expect(progressText(job('8', { status: 'running', progress: {} }))).toBe('')
  })
})
