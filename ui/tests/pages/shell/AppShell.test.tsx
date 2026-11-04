import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { bannerText } from '../../../src/pages/shell/MarketBanner'
import { istTime } from '../../../src/format/time'
import { changes, json, me } from '../admin/serve'
import { FakeEventSource } from '../../support/fakeEventSource'
import { CLOSED, renderAt, signedIn, signedOut } from '../../support/routed'

const CLOSE_1540 = Date.UTC(2026, 9, 30, 10, 10)

describe('the market-hours banner', () => {
  it('shows while market/status says the session is open, with the close in force', async () => {
    renderAt('/', {
      'GET /api/v1/market/status': json({ ...CLOSED, trading_day: true, session_open: true, closes_ts: CLOSE_1540 }),
    })
    expect(await screen.findByRole('status')).toHaveTextContent('Backtesting resumes at the close, 15:40')
  })

  it('says every weekday is held when no holiday is entered, and is absent while closed', () => {
    const open = { ...CLOSED, trading_day: true, session_open: true, closes_ts: CLOSE_1540, holidays_entered: false }
    expect(bannerText(open)).toBe(
      'Backtesting resumes at the close, 15:40. No exchange holiday is entered, so every weekday is held',
    )
    expect(bannerText(CLOSED)).toBeNull()
    expect(bannerText({ ...open, closes_ts: null, holidays_entered: true })).toBe(
      'Backtesting resumes at the close',
    )
    expect(istTime(CLOSE_1540)).toBe('15:40')
  })
})

describe('the shell', () => {
  it('names the user, links the pages and signs out to the login page', async () => {
    let signed = true
    const { sent, router } = renderAt('/', {
      'GET /api/v1/auth/me': (body) => (signed ? signedIn('admin')(body) : signedOut(body)),
      'GET /api/v1/auth/identity': json({ access_email: 'ann@example.com' }),
      'POST /api/v1/auth/logout': () => {
        signed = false
        return new Response(null, { status: 204 })
      },
    })
    expect(await screen.findByText('ann')).toBeInTheDocument()
    for (const name of ['StrategySpace', 'Strategies', 'New strategy', 'Jobs', 'Admin']) {
      expect(screen.getByRole('link', { name })).toBeInTheDocument()
    }
    await userEvent.click(screen.getByRole('button', { name: 'Sign out' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(changes(sent)).toEqual([{ method: 'POST', path: '/api/v1/auth/logout', csrf: 'the-csrf', body: undefined }])
  })

  it('offers the admin link to the admin only', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    expect(await screen.findByRole('button', { name: 'Sign out' })).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Admin' })).not.toBeInTheDocument()
  })
})

const JOBS = '/api/v1/jobs?limit=100'
const page = (items: unknown[]) => ({ items, next_cursor: null, total: items.length })
const job = (id: string, status: string) => ({
  job_id: id,
  kind: 'builder_run',
  target: {},
  status,
  progress: null,
  reason: null,
  starts_after_ts: null,
  error: null,
})

describe('the shell around every page', () => {
  it('links every page a user has from the side navigation', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user'), [`GET ${JOBS}`]: json(page([])) })
    const nav = await screen.findByRole('navigation', { name: 'Pages' })
    for (const name of ['Strategies', 'New strategy', 'Runs', 'Shared with me', 'Replay', 'Jobs']) {
      expect(within(nav).getByRole('link', { name })).toBeInTheDocument()
    }
  })

  it('counts the running and queued jobs, and follows the job stream', async () => {
    let jobs = [job('a', 'running'), job('b', 'queued'), job('c', 'done')]
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user'), [`GET ${JOBS}`]: () => Response.json(page(jobs)) })
    expect(await screen.findByRole('link', { name: '1 running, 1 queued' })).toBeInTheDocument()
    jobs = [job('a', 'done'), job('b', 'running'), job('c', 'done')]
    await waitFor(() => expect(FakeEventSource.opened.length).toBe(1))
    expect(FakeEventSource.opened[0].url).toBe('/api/v1/jobs/stream')
    act(() => FakeEventSource.opened[0].send('job', { job_id: 'a', status: 'done' }))
    expect(await screen.findByRole('link', { name: '1 running' }, { timeout: 3000 })).toBeInTheDocument()
  })

  it('closes the job stream on signing out', async () => {
    let signed = true
    renderAt('/', {
      'GET /api/v1/auth/me': (body) => (signed ? signedIn('user')(body) : signedOut(body)),
      'GET /api/v1/auth/identity': json({ access_email: null }),
      'POST /api/v1/auth/logout': () => {
        signed = false
        return new Response(null, { status: 204 })
      },
    })
    await waitFor(() => expect(FakeEventSource.opened.length).toBe(1))
    await userEvent.click(screen.getByRole('button', { name: 'Sign out' }))
    await waitFor(() => expect(FakeEventSource.opened[0].closed).toBe(true))
  })

  it('reminds the admin of a stale repo rate on every page', async () => {
    const stale = me([{ kind: 'risk_free_rate_stale', last_entered_ts: Date.now() - 9 * 86_400_000 }])
    renderAt('/strategies', { 'GET /api/v1/auth/me': stale, 'GET /api/v1/strategies?limit=500': json(page([])) })
    expect(await screen.findByText('Update the repo rate: last entered 9 days ago')).toBeInTheDocument()
  })

  it('keeps a user off the admin pages and sends them home', async () => {
    const { router } = renderAt('/admin/users', { 'GET /api/v1/auth/me': signedIn('user') })
    await waitFor(() => expect(router.state.location.pathname).toBe('/'))
    expect(screen.queryByRole('navigation', { name: 'Admin pages' })).not.toBeInTheDocument()
  })

  it('lists the admin pages for the admin', async () => {
    renderAt('/admin/usage', { 'GET /api/v1/auth/me': signedIn('admin') })
    const nav = await screen.findByRole('navigation', { name: 'Admin pages' })
    for (const name of ['Users', 'Usage', 'All jobs', 'Storage', 'Costs', 'Rates', 'Holidays', 'Events', 'Settings', 'Market', 'Audit']) {
      expect(within(nav).getByRole('link', { name })).toBeInTheDocument()
    }
  })

  it('switches the theme and keeps the choice', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    await userEvent.selectOptions(await screen.findByLabelText('Theme'), 'dark')
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(localStorage.getItem('ssp-theme')).toBe('dark')
    await userEvent.selectOptions(screen.getByLabelText('Theme'), 'system')
    expect(document.documentElement.dataset.theme).toBeUndefined()
    expect(localStorage.getItem('ssp-theme')).toBeNull()
  })
})

describe('the routes of the dashboard', () => {
  it.each([
    '/runs',
    '/shared',
    '/replay',
    '/compare?runs=a,b',
    '/sweeps/new?strategy=s',
    '/sweeps/s1',
    '/analyses/a1',
    '/strategies/s1',
    '/strategies/s1/v/2',
  ])('opens %s for a signed-in user', async (path) => {
    const { router } = renderAt(path, { 'GET /api/v1/auth/me': signedIn('user') })
    expect(await screen.findByRole('button', { name: 'Sign out' })).toBeInTheDocument()
    await waitFor(() => expect(router.state.matches.at(-1)?.routeId).not.toBe('__root__'))
    expect(router.state.matches.some((match) => match.status === 'notFound')).toBe(false)
    expect(router.state.location.pathname).toBe(path.split('?')[0])
  })
})
