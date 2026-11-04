import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { changes, confirmChange, json } from './serve'

const JOBS = 'GET /api/v1/admin/jobs?limit=100'
const job = (id: string, fields: object) => ({
  job_id: id,
  kind: 'builder_run',
  target: { run_id: 'r1' },
  status: 'running',
  progress: { days_done: 3, days_total: 40 },
  reason: null,
  starts_after_ts: null,
  error: null,
  owner: { id: 'u2', username: 'ann' },
  name: 'straddle',
  created_ts: 1_793_449_800_000,
  started_ts: 1_793_449_860_000,
  ...fields,
})
const page = (items: unknown[], next: string | null = null) => json({ items, next_cursor: next, total: items.length })

describe('AdminJobsPage', () => {
  it("lists every user's jobs with their owner, progress and when they started", async () => {
    renderAt('/admin/jobs', { [JOBS]: page([job('j1', {})]) })
    const row = (await screen.findByRole('cell', { name: 'straddle' })).closest('tr') as HTMLElement
    expect(within(row).getByText('ann')).toBeInTheDocument()
    expect(within(row).getByText('Run')).toBeInTheDocument()
    expect(within(row).getByText('running')).toBeInTheDocument()
    expect(within(row).getByText('3 of 40 days')).toBeInTheDocument()
    expect(within(row).getByText('2026-10-31 18:01')).toBeInTheDocument()
  })

  it('says when a held job starts', async () => {
    renderAt('/admin/jobs', {
      [JOBS]: page([job('j1', { status: 'queued', starts_after_ts: 1_793_449_800_000, started_ts: null })]),
    })
    expect(await screen.findByText('held, starts after 2026-10-31 18:00')).toBeInTheDocument()
  })

  it('names a job with no owner as the system', async () => {
    renderAt('/admin/jobs', {
      [JOBS]: page([job('j1', { kind: 'registry_check', owner: null, name: null, status: 'failed', error: 'no archive' })]),
    })
    const row = (await screen.findByRole('cell', { name: 'system' })).closest('tr') as HTMLElement
    expect(within(row).getByText('no archive')).toBeInTheDocument()
    expect(within(row).queryByRole('button')).not.toBeInTheDocument()
  })

  it('cancels a queued job after naming it, and says it is cancelled', async () => {
    const { sent } = renderAt('/admin/jobs', {
      [JOBS]: page([job('j1', { status: 'queued' })]),
      'POST /api/v1/admin/jobs/j1/cancel': json({ job_id: 'j1', cancelled: true }, 202),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Cancel straddle of ann' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Cancel straddle of ann')
    expect(await screen.findByRole('status')).toHaveTextContent('The job is cancelled')
    expect(changes(sent)).toEqual([
      { method: 'POST', path: '/api/v1/admin/jobs/j1/cancel', csrf: 'the-csrf', body: undefined },
    ])
  })

  it('says a running job is only asked to stop', async () => {
    renderAt('/admin/jobs', {
      [JOBS]: page([job('j1', {})]),
      'POST /api/v1/admin/jobs/j1/cancel': json({ job_id: 'j1', cancelled: false }, 202),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Cancel straddle of ann' }))
    await confirmChange('straddle')
    expect(await screen.findByRole('status')).toHaveTextContent('The job is asked to stop')
  })

  it('shows the refusal of a job that has already finished', async () => {
    renderAt('/admin/jobs', {
      [JOBS]: page([job('j1', {})]),
      'POST /api/v1/admin/jobs/j1/cancel': json({ error: { code: 'conflict', message: 'the job has already finished' } }, 409),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Cancel straddle of ann' }))
    await confirmChange('straddle')
    expect(await screen.findByRole('alert')).toHaveTextContent('the job has already finished')
  })

  it('offers no cancel on a job that has ended', async () => {
    renderAt('/admin/jobs', { [JOBS]: page([job('j1', { status: 'done' })]) })
    await screen.findByRole('cell', { name: 'straddle' })
    expect(screen.queryByRole('button', { name: /^Cancel/ })).not.toBeInTheDocument()
  })

  it('asks the server for the status chosen', async () => {
    const { sent } = renderAt('/admin/jobs', {
      [JOBS]: page([job('j1', {})]),
      [`${JOBS}&status=queued`]: page([job('j2', { name: 'iron fly', status: 'queued' })]),
    })
    await screen.findByRole('cell', { name: 'straddle' })
    await userEvent.selectOptions(screen.getByLabelText('Status'), 'queued')
    expect(await screen.findByRole('cell', { name: 'iron fly' })).toBeInTheDocument()
    expect(sent.some((each) => each.path === '/api/v1/admin/jobs?limit=100&status=queued')).toBe(true)
  })

  it('shows the next page after the rows it has', async () => {
    renderAt('/admin/jobs', {
      [JOBS]: json({ items: [job('j1', {})], next_cursor: 'abc', total: 2 }),
      [`${JOBS}&cursor=abc`]: json({ items: [job('j2', { name: 'iron fly' })], next_cursor: null, total: 2 }),
    })
    expect(await screen.findByText('1 of 2 jobs')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Show more' }))
    expect(await screen.findByRole('cell', { name: 'iron fly' })).toBeInTheDocument()
    expect(screen.getByRole('cell', { name: 'straddle' })).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Show more' })).not.toBeInTheDocument())
  })
})
