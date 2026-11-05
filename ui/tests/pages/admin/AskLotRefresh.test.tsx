import type { QueryClient } from '@tanstack/react-query'
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { adminJobsKey } from '../../../src/api/queries/admin'
import { renderAt } from '../../support/routed'
import { AT, MARKET, overview } from './marketFixture'
import { type Route, changes, confirmChange, json, me } from './serve'

const REFRESH = '/api/v1/admin/market/lot-refresh'
const BUTTON = 'Queue a lot refresh'
const JOBS = '/api/v1/admin/jobs?limit=100&status='
const ACTIVE = ['queued', 'claimed', 'running']
const CLOSE = Date.parse('2026-10-19T15:40:00+05:30')
const POLL_MS = 2_000
const FAILED = { kind: 'lot_refresh_failed' as const, failed_ts: AT, error: 'the file passed 268435456 bytes' }

function job(status: string, starts: number | null) {
  return {
    job_id: 'j1',
    kind: 'lot_refresh',
    target: { after_close: '2026-10-19' },
    status,
    progress: null,
    reason: null,
    starts_after_ts: starts,
    error: null,
    owner: null,
    name: null,
    created_ts: AT,
    started_ts: null,
    finished_ts: null,
  }
}

function theJob(first: string | null = 'queued', starts: number | null = null) {
  const held = { status: first }
  const routes: Record<string, Route> = Object.fromEntries(
    ACTIVE.map((status) => [
      `GET ${JOBS}${status}`,
      () => Response.json({ items: held.status === status ? [job(status, starts)] : [], next_cursor: null, total: 0 }),
    ]),
  )
  return {
    routes,
    become(next: string | null) {
      held.status = next
    },
  }
}

function section() {
  return screen.findByRole('group', { name: 'Daily lot refresh' })
}

async function ask() {
  await userEvent.click(await screen.findByRole('button', { name: BUTTON }))
  await confirmChange('lot refresh')
}

function readAgain(client: QueryClient) {
  return client.invalidateQueries({ queryKey: adminJobsKey })
}

function accepted() {
  return { [`POST ${REFRESH}`]: json({ job_id: 'j1' }, 202) }
}

function ended(status: string, summary: unknown, error: string | null = null) {
  return { ...overview, lot_refresh: { configured: true, last: { status, finished_ts: AT + 1, error, summary } } }
}

describe('asking for a lot refresh', () => {
  it('names what it does first, then posts with the CSRF token and no body', async () => {
    const { sent } = renderAt('/admin/market', { [MARKET]: json(overview), ...accepted(), ...theJob().routes })
    await userEvent.click(await screen.findByRole('button', { name: BUTTON }))
    expect(changes(sent)).toEqual([])
    await confirmChange(/lot refresh.*broker's public master.*held while the session is open/)
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({ method: 'POST', path: REFRESH, csrf: 'the-csrf', body: undefined })
  })

  it('says it is queued, and when a held one starts', async () => {
    const first = renderAt('/admin/market', { [MARKET]: json(overview), ...accepted(), ...theJob().routes })
    await ask()
    expect(await within(await section()).findByRole('status')).toHaveTextContent(/^The lot refresh is queued$/)
    first.view.unmount()
    renderAt('/admin/market', { [MARKET]: json(overview), ...accepted(), ...theJob('queued', CLOSE).routes })
    await ask()
    expect(await within(await section()).findByText('The lot refresh is queued, starts after 15:40')).toBeInTheDocument()
  })

  it('says it is running, and offers no second one meanwhile', async () => {
    const watched = theJob()
    const { client } = renderAt('/admin/market', { [MARKET]: json(overview), ...accepted(), ...watched.routes })
    await ask()
    await within(await section()).findByText('The lot refresh is queued')
    expect(screen.getByRole('button', { name: BUTTON })).toBeDisabled()
    watched.become('running')
    await readAgain(client)
    expect(await screen.findByText('The lot refresh is running')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: BUTTON })).toBeDisabled()
  })

  it('counts a claimed job as running', async () => {
    renderAt('/admin/market', { [MARKET]: json(overview), ...accepted(), ...theJob('claimed').routes })
    await ask()
    expect(await screen.findByText('The lot refresh is running')).toBeInTheDocument()
  })

  it('reads the statuses in the order a job moves, so one moving on is never taken for ended', async () => {
    const watched = theJob('queued')
    const { sent } = renderAt('/admin/market', {
      [MARKET]: json(overview),
      ...accepted(),
      ...watched.routes,
      [`GET ${JOBS}queued`]: () => {
        watched.become('running')
        return Response.json({ items: [], next_cursor: null, total: 0 })
      },
    })
    await ask()
    expect(await screen.findByText('The lot refresh is running')).toBeInTheDocument()
    const reads = sent.filter((each) => each.path.startsWith(JOBS)).map((each) => each.path.slice(JOBS.length))
    expect(reads).toEqual(ACTIVE)
  })

  it('says done once the job has ended, with what the refresh did, and the failed reminder goes', async () => {
    const watched = theJob()
    let market = overview as unknown
    let reminders = [FAILED]
    const { client } = renderAt('/admin/market', {
      [MARKET]: () => Response.json(market),
      'GET /api/v1/auth/me': (body) => me(reminders)(body),
      ...accepted(),
      ...watched.routes,
    })
    await screen.findByText(/^The lot refresh failed at/)
    await ask()
    await within(await section()).findByText('The lot refresh is queued')
    market = ended('done', { file_date: '2026-10-31', added: 5, corrected: 0, unchanged: 328 })
    reminders = []
    watched.become(null)
    await readAgain(client)
    const refresh = await section()
    expect(await within(refresh).findByText('The lot refresh is done')).toBeInTheDocument()
    expect(refresh).toHaveTextContent('on the file of 2026-10-31: 5 added, 0 corrected, 328 unchanged')
    await waitFor(() => expect(screen.queryByText(/^The lot refresh failed at/)).not.toBeInTheDocument())
    expect(screen.getByRole('button', { name: BUTTON })).toBeEnabled()
  })

  it('says a refresh that failed as failed, never done, and the reminder comes', async () => {
    const watched = theJob()
    let market = overview as unknown
    let reminders: (typeof FAILED)[] = []
    const { client } = renderAt('/admin/market', {
      [MARKET]: () => Response.json(market),
      'GET /api/v1/auth/me': (body) => me(reminders)(body),
      ...accepted(),
      ...watched.routes,
    })
    await ask()
    await within(await section()).findByText('The lot refresh is queued')
    market = ended('failed', null, FAILED.error)
    reminders = [FAILED]
    watched.become(null)
    await readAgain(client)
    const refresh = await section()
    expect(await within(refresh).findByRole('alert')).toHaveTextContent('The daily lot refresh failed at')
    expect(await screen.findByText(/^The lot refresh failed at/)).toBeInTheDocument()
    expect(refresh).not.toHaveTextContent('The lot refresh is done')
  })

  it('says nothing of done for a refresh that was cancelled', async () => {
    const watched = theJob()
    let market = overview as unknown
    const { client } = renderAt('/admin/market', {
      [MARKET]: () => Response.json(market),
      ...accepted(),
      ...watched.routes,
    })
    await ask()
    await within(await section()).findByText('The lot refresh is queued')
    market = ended('cancelled', null)
    watched.become(null)
    await readAgain(client)
    const refresh = await section()
    expect(await within(refresh).findByText(/^The last daily lot refresh was cancelled/)).toBeInTheDocument()
    expect(refresh).not.toHaveTextContent('The lot refresh is done')
    expect(within(refresh).queryByRole('status')).not.toBeInTheDocument()
  })

  it('reads the job every two seconds until it has ended', async () => {
    const watched = theJob()
    const { client } = renderAt('/admin/market', { [MARKET]: json(overview), ...accepted(), ...watched.routes })
    await ask()
    await within(await section()).findByText('The lot refresh is queued')
    const pollNow = () => {
      const query = client.getQueryCache().find({ queryKey: [...adminJobsKey, 'watched', 'j1'] })
      const poll = query?.observers[0]?.options.refetchInterval
      return typeof poll === 'function' && query ? poll(query as never) : poll
    }
    expect(pollNow()).toBe(POLL_MS)
    watched.become(null)
    await readAgain(client)
    await waitFor(() => expect(pollNow()).toBe(false))
  })

  it('shows why the job could not be read', async () => {
    renderAt('/admin/market', {
      [MARKET]: json(overview),
      ...accepted(),
      ...theJob().routes,
      [`GET ${JOBS}queued`]: json({ error: { code: 'internal', message: 'the jobs failed' } }, 500),
    })
    await ask()
    expect(await within(await section()).findByRole('alert')).toHaveTextContent('the jobs failed')
  })

  it('shows the refusal of a second one, and can be asked again', async () => {
    const waiting = { error: { code: 'conflict', message: 'a lot refresh is already waiting or running' } }
    renderAt('/admin/market', { [MARKET]: json(overview), [`POST ${REFRESH}`]: json(waiting, 409) })
    await ask()
    expect(await within(await section()).findByRole('alert')).toHaveTextContent('a lot refresh is already waiting or running')
    expect(screen.getByRole('button', { name: BUTTON })).toBeEnabled()
    expect(within(await section()).queryByRole('status')).not.toBeInTheDocument()
  })

  it('shows the refusal of a server with no master set', async () => {
    const unset = { error: { code: 'unconfigured', message: 'SSP_LOT_MASTER_URL is unset' } }
    renderAt('/admin/market', { [MARKET]: json(overview), [`POST ${REFRESH}`]: json(unset, 422) })
    await ask()
    expect(await within(await section()).findByRole('alert')).toHaveTextContent('SSP_LOT_MASTER_URL is unset')
  })

  it('offers none while the refresh is not configured, and says why', async () => {
    renderAt('/admin/market', { [MARKET]: json({ ...overview, lot_refresh: { configured: false, last: null } }) })
    expect(await screen.findByRole('button', { name: BUTTON })).toBeDisabled()
    expect(screen.getByText('A refresh needs SSP_LOT_MASTER_URL.')).toBeInTheDocument()
  })
})
