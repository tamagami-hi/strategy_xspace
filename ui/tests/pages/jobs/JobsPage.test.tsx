import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { durationText, kindName, noteOf, progressText } from '../../../src/pages/jobs/JobsPage'
import { changes, held, json } from '../admin/serve'
import { CLOSE_1540, JOBS_PATH, job, page } from '../runs/fixtures'
import { renderAt } from '../../support/routed'

const START = Date.UTC(2026, 9, 30, 4, 0, 0)
const KINDS_SENT = join(process.cwd(), '..', 'crates', 'ssp-app', 'src', 'jobs', 'kind.rs')

const JOBS = [
  job('1', { starts_after_ts: CLOSE_1540 }),
  job('2', { status: 'running', progress: { days_done: 3, days_total: 7 }, started_ts: START }),
  job('3', { reason: 'requeued_at_open' }),
  job('4', {
    status: 'done',
    progress: { days_total: 7, days_traded: 6 },
    started_ts: START,
    finished_ts: START + 125_000,
  }),
  job('5', { kind: 'analysis', target: {} }),
  job('6', { status: 'failed', error: 'the run was stopped' }),
]

async function cancelOne() {
  await userEvent.click((await screen.findAllByRole('button', { name: /^Actions for the / }))[0])
  await userEvent.click(screen.getByRole('menuitem', { name: 'Cancel' }))
}

function cellsOf(rows: HTMLElement[]) {
  return rows.map((row) => within(row).queryAllByRole('cell').map((cell) => cell.textContent)).filter((cells) => cells.length > 0)
}

describe('the jobs list', () => {
  it('names every kind of job the server sends in plain words', () => {
    const sent = [...readFileSync(KINDS_SENT, 'utf8').matchAll(/Self::\w+ => "([a-z_]+)"/g)].map(([, kind]) => kind)
    expect(sent).toContain('rate_import')
    expect(sent.filter((kind) => kindName(kind) === kind)).toEqual([])
  })

  it('names a market read in plain words', async () => {
    renderAt('/jobs', { [JOBS_PATH]: json(page([job('7', { kind: 'market_read', target: {} })])) })
    expect(await screen.findByRole('cell', { name: 'Market read' })).toBeInTheDocument()
  })

  it('shows each job, newest first, with its progress, its times and duration, a held one with when it starts and one stopped at the open', async () => {
    renderAt('/jobs', { [JOBS_PATH]: json(page(JOBS)) })
    await screen.findByRole('cell', { name: '3 of 7 days' })
    const created = '2026-10-30 09:15'
    const started = '2026-10-30 09:30'
    const finished = '2026-10-30 09:32'
    const waiting = [created, 'not started', 'not finished', '']
    const [running] = cellsOf(screen.getAllByRole('row')).filter((cells) => cells[3] === '3 of 7 days')
    expect(running.slice(0, 7)).toEqual(['Run', 'The run', 'running', '3 of 7 days', created, started, 'not finished'])
    expect(running[9]).toBe('')
    expect(screen.getAllByRole('button', { name: /^Actions for the run of / })).toHaveLength(3)
    expect(cellsOf(screen.getAllByRole('row')).filter((cells) => cells !== running && cells[2] !== 'running')).toEqual([
      ['Run', 'The run', 'failed', '', ...waiting, 'the run was stopped', ''],
      ['Analysis', '', 'queued', '', ...waiting, '', ''],
      ['Run', 'Results', 'done', '6 of 7 days traded', created, started, finished, '2 min 05 s', '', ''],
      ['Run', 'The run', 'queued', '', ...waiting, 'requeued at the open', ''],
      ['Run', 'The run', 'queued', '', ...waiting, 'starts after 15:40', ''],
    ])
  })

  it('heads the times by what each says', async () => {
    renderAt('/jobs', { [JOBS_PATH]: json(page(JOBS)) })
    const table = await screen.findByRole('table', { name: 'Jobs' })
    expect(within(table).getAllByRole('columnheader').map((cell) => cell.textContent).slice(4, 8)).toEqual(['Created', 'Started', 'Finished', 'Duration'])
  })

  it('reads every page of the jobs, so a newer job past the first page still shows', async () => {
    renderAt('/jobs', {
      [JOBS_PATH]: json(page([job('1', {})], 'next')),
      [`${JOBS_PATH}&cursor=next`]: json(page([job('2', { status: 'running' })])),
    })
    await screen.findByRole('cell', { name: 'running' })
    expect(cellsOf(screen.getAllByRole('row')).map((cells) => cells[2])).toEqual(['running', 'queued'])
  })

  it('links each job to what it works on', async () => {
    renderAt('/jobs', {
      [JOBS_PATH]: json(
        page([
          ...JOBS,
          job('7', { kind: 'sweep', target: { sweep_id: 'w1' }, status: 'done' }),
          job('8', { kind: 'analysis', target: { analysis_id: 'a1' }, status: 'done' }),
        ]),
      ),
    })
    expect(await screen.findByRole('link', { name: 'Results' })).toHaveAttribute('href', '/runs/run-4')
    expect(screen.getByRole('link', { name: 'The sweep' })).toHaveAttribute('href', '/sweeps/w1')
    expect(screen.getByRole('link', { name: 'The analysis' })).toHaveAttribute('href', '/analyses/a1')
  })

  it('names what each job works on once the lists are read, and finds it by that name', async () => {
    renderAt('/jobs', {
      [JOBS_PATH]: json(
        page([
          JOBS[3],
          job('8', { kind: 'analysis', target: { analysis_id: 'a1' }, status: 'done' }),
          job('9', { status: 'done', target: { run_id: 'gone' } }),
        ]),
      ),
      'GET /api/v1/runs?limit=500': json(page([{ id: 'run-4', name: 'the NIFTY straddle' }])),
      'GET /api/v1/analyses?limit=500': json(
        page([{ id: 'a1', subject_kind: 'run', subjects: [{ id: 'run-4', name: 'the NIFTY straddle' }] }]),
      ),
      'GET /api/v1/sweeps?limit=500': json(page([])),
    })
    expect(await screen.findByRole('link', { name: 'the NIFTY straddle' })).toHaveAttribute('href', '/runs/run-4')
    expect(screen.getByRole('link', { name: 'Analysis of the NIFTY straddle' })).toHaveAttribute('href', '/analyses/a1')
    expect(screen.getByRole('cell', { name: 'a run since removed' })).toBeInTheDocument()
    await userEvent.type(screen.getByRole('searchbox', { name: /Search/ }), 'straddle')
    expect(screen.getAllByRole('link', { name: /straddle/ })).toHaveLength(2)
    expect(screen.queryByText('a run since removed')).not.toBeInTheDocument()
  })

  it('draws no row until its name is read, so a name never makes a drawn row taller', async () => {
    const runs = held()
    renderAt('/jobs', {
      [JOBS_PATH]: json(page([JOBS[3]])),
      'GET /api/v1/runs?limit=500': runs.route,
      'GET /api/v1/analyses?limit=500': json(page([])),
      'GET /api/v1/sweeps?limit=500': json(page([])),
    })
    expect(await screen.findByText('Reading the jobs…')).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Results' })).not.toBeInTheDocument()
    runs.answer(page([{ id: 'run-4', name: 'the NIFTY straddle' }]))
    expect(await screen.findByRole('link', { name: 'the NIFTY straddle' })).toHaveAttribute('href', '/runs/run-4')
    expect(screen.queryByText('Reading the jobs…')).not.toBeInTheDocument()
  })

  it('names each job that follows a run by what it does, and finds it by that', async () => {
    const subjects = [{ id: 'run-4', name: 'the NIFTY straddle' }]
    const follow = (id: string, kind: string, title: string) =>
      job(id, { kind, target: { analysis_id: `a${id}` }, status: 'done', analysis: { subject_kind: 'run', subjects, title } })
    renderAt('/jobs', {
      [JOBS_PATH]: json(
        page([
          follow('1', 'analysis', 'Full analysis'),
          follow('2', 'market_read', 'Greek attribution'),
          follow('3', 'analysis', 'Charts of the Greek attribution'),
        ]),
      ),
      'GET /api/v1/runs?limit=500': json(page([{ id: 'run-4', name: 'the NIFTY straddle' }])),
      'GET /api/v1/analyses?limit=500': json(page(['a1', 'a2', 'a3'].map((id) => ({ id, subject_kind: 'run', subjects })))),
      'GET /api/v1/sweeps?limit=500': json(page([])),
    })
    const named = [
      ['Full analysis of the NIFTY straddle', '/analyses/a1'],
      ['Greek attribution of the NIFTY straddle', '/analyses/a2'],
      ['Charts of the Greek attribution of the NIFTY straddle', '/analyses/a3'],
    ]
    await screen.findByRole('link', { name: named[0][0] })
    for (const [name, href] of named) {
      expect(screen.getByRole('link', { name })).toHaveAttribute('href', href)
    }
    await userEvent.type(screen.getByRole('searchbox', { name: /Search/ }), 'charts')
    expect(screen.getAllByRole('link', { name: /NIFTY straddle/ }).map((link) => link.textContent)).toEqual([named[2][0]])
  })

  it('reads the lists again before it calls a job\'s sweep removed, so a new sweep is named', async () => {
    const reads: number[] = []
    const sweeps = () => {
      reads.push(reads.length)
      const items = reads.length === 1 ? [] : [{ id: 'w1', run_fields: { name: 'the new sweep' }, strategy: { name: 'wings', version: 1 } }]
      return Response.json(page(items))
    }
    renderAt('/jobs', {
      [JOBS_PATH]: json(page([job('7', { kind: 'sweep', target: { sweep_id: 'w1' }, status: 'done' })])),
      'GET /api/v1/runs?limit=500': json(page([])),
      'GET /api/v1/analyses?limit=500': json(page([])),
      'GET /api/v1/sweeps?limit=500': sweeps,
    })
    expect(await screen.findByRole('link', { name: 'the new sweep' })).toHaveAttribute('href', '/sweeps/w1')
    expect(screen.queryByText('a sweep since removed')).not.toBeInTheDocument()
    expect(reads).toHaveLength(2)
  })

  it('calls nothing removed when the lists cannot be read, and asks once', async () => {
    const { sent } = renderAt('/jobs', {
      [JOBS_PATH]: json(page([job('7', { kind: 'sweep', target: { sweep_id: 'w1' }, status: 'done' })])),
    })
    expect(await screen.findByRole('link', { name: 'The sweep' })).toHaveAttribute('href', '/sweeps/w1')
    const asked = () => sent.filter((each) => each.path === '/api/v1/sweeps?limit=500').length
    await waitFor(() => expect(asked()).toBe(2))
    expect(screen.getByRole('link', { name: 'The sweep' })).toBeInTheDocument()
    expect(asked()).toBe(2)
  })

  it('keeps its column of actions when no job can be cancelled, so a poll never adds or drops a column', async () => {
    renderAt('/jobs', { [JOBS_PATH]: json(page([JOBS[3]])) })
    const table = await screen.findByRole('table', { name: 'Jobs' })
    expect(within(table).getAllByRole('columnheader').map((cell) => cell.textContent)).toEqual([
      'Kind',
      'Of',
      'Status',
      'Progress',
      'Created',
      'Started',
      'Finished',
      'Duration',
      'Note',
      '',
    ])
    expect(within(table).queryByRole('button', { name: /^Actions for / })).toBeNull()
  })

  it('cancels a queued run through its run', async () => {
    const { sent } = renderAt('/jobs', {
      [JOBS_PATH]: json(page([JOBS[0]])),
      'POST /api/v1/runs/run-1/cancel': json({ run_id: 'run-1', cancelled: true }, 202),
    })
    await cancelOne()
    expect(changes(sent)).toEqual([
      { method: 'POST', path: '/api/v1/runs/run-1/cancel', csrf: 'the-csrf', body: undefined },
    ])
  })

  it.each(['sweep', 'walk_forward'])('cancels a %s through its sweep, and it may be claimed', async (kind) => {
    const { sent } = renderAt('/jobs', {
      [JOBS_PATH]: json(page([job('1', { kind, target: { sweep_id: 'w1' }, status: 'claimed' })])),
      'POST /api/v1/sweeps/w1/cancel': json({ sweep_id: 'w1', cancelled: false }, 202),
    })
    await cancelOne()
    expect(changes(sent)).toEqual([
      { method: 'POST', path: '/api/v1/sweeps/w1/cancel', csrf: 'the-csrf', body: undefined },
    ])
  })

  it('offers no cancel for a kind with no route of the user', async () => {
    renderAt('/jobs', {
      [JOBS_PATH]: json(
        page([
          job('1', { kind: 'analysis', target: { analysis_id: 'a1' } }),
          job('2', { kind: 'transcode', target: { dates: [] } }),
          job('3', { kind: 'market_scan', target: {} }),
        ]),
      ),
    })
    await screen.findByRole('cell', { name: 'Market scan' })
    expect(screen.queryByRole('button', { name: /^Actions for/ })).not.toBeInTheDocument()
  })

  it('shows why a cancel was refused', async () => {
    renderAt('/jobs', {
      [JOBS_PATH]: json(page([JOBS[0]])),
      'POST /api/v1/runs/run-1/cancel': json({ error: { code: 'conflict', message: 'the run has already finished' } }, 409),
    })
    await cancelOne()
    expect(await screen.findByRole('alert')).toHaveTextContent('the run has already finished')
  })

  it("says a run waits for its day's scan and shows no progress before its first day", () => {
    expect(noteOf(job('7', { reason: 'awaiting_scan' }))).toBe("waits for the day's scan")
    expect(progressText(job('8', { status: 'running', progress: {} }))).toBe('')
  })

  it('says both why a job came back and when it starts, while the session holds it', () => {
    const held = job('9', { reason: 'requeued_at_open', starts_after_ts: CLOSE_1540 })
    expect(noteOf(held)).toBe('requeued at the open, starts after 15:40')
  })

  it('drops a reason once the job has moved on from it', () => {
    expect(noteOf(job('10', { status: 'done', reason: 'requeued_at_open' }))).toBe('')
  })

  it('counts a sweep in trials', () => {
    expect(progressText(job('11', { status: 'running', progress: { trials_done: 12, trials_total: 40 } }))).toBe('12 of 40 trials')
  })

  it('names the trials a sweep is running and their day', () => {
    const running = { trials_done: 0, trials_running: 8, trials_total: 8, days_done: 30, days_total: 63 }
    expect(progressText(job('18', { status: 'running', progress: running }))).toBe('0 of 8 trials; 8 running, 30 of 63 days')
    const between = { trials_done: 8, trials_running: 0, trials_total: 16, days_done: 63, days_total: 63 }
    expect(progressText(job('19', { status: 'running', progress: between }))).toBe('8 of 16 trials')
    const earlier = { trials_done: 3, trials_total: 8, days_done: 5, days_total: 63 }
    expect(progressText(job('20', { status: 'running', progress: earlier }))).toBe('3 of 8 trials')
  })

  it('says one day and one trial in the singular', () => {
    expect(progressText(job('15', { status: 'running', progress: { days_done: 0, days_total: 1 } }))).toBe('0 of 1 day')
    expect(progressText(job('16', { status: 'done', progress: { days_total: 1, days_traded: 1 } }))).toBe('1 of 1 day traded')
    expect(progressText(job('17', { status: 'running', progress: { trials_done: 0, trials_total: 1 } }))).toBe('0 of 1 trial')
  })

  it('counts a running job up to now, and leaves unknown times blank', () => {
    const running = job('12', { status: 'running', started_ts: START })
    expect(durationText(running, START + 3_725_000)).toBe('1 h 02 min')
    expect(durationText(running, START + 42_000)).toBe('42 s')
    expect(durationText(job('13', { status: 'running' }), START)).toBe('')
    expect(durationText(job('14', { status: 'done', started_ts: START }), START)).toBe('')
  })
})
