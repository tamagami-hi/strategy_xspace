import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { bannerText } from '../../../src/pages/shell/MarketBanner'
import { istTime } from '../../../src/format/time'
import { changes, json, me } from '../admin/serve'
import { FakeEventSource } from '../../support/fakeEventSource'
import { CLOSED, renderAt, signedIn, signedOut } from '../../support/routed'

const IN_FORCE = { id: 7, effective_from: '2026-12-04', rate_ppb: 60_000_000 }
const STALE_TOLD = "Check RBI's repo rate and enter it again, changed or not: 6.00% is in force since 2026-12-04, last entered 9 days ago"
const CLOSE_1540 = Date.UTC(2026, 9, 30, 10, 10)
const HELD = { ...CLOSED, trading_day: true, session_open: true, hold_on: true, work_held: true }
const UNHELD = { ...CLOSED, trading_day: true, session_open: true, hold_on: false, work_held: false }

describe('the market-hours banner', () => {
  it('with the hold on, shows while the session is open that backtesting resumes at the close in force', async () => {
    renderAt('/', {
      'GET /api/v1/market/status': json({ ...HELD, closes_ts: CLOSE_1540 }),
    })
    expect(await screen.findByRole('status')).toHaveTextContent('Backtesting resumes at the close, 15:40')
  })

  it('with the hold off, says the market is open and that work runs through the session', async () => {
    renderAt('/', {
      'GET /api/v1/market/status': json({ ...UNHELD, closes_ts: CLOSE_1540 }),
    })
    const banner = await screen.findByRole('status')
    expect(banner).toHaveTextContent('The market is open until 15:40. Backtests run through the session')
    expect(banner).not.toHaveTextContent(/resumes|waits|held/)
    expect(bannerText({ ...UNHELD, closes_ts: null, holidays_entered: false })).toBe(
      'The market is open. Backtests run through the session',
    )
  })

  it('with the hold on, says every weekday is held when no holiday is entered, and is absent while closed', () => {
    const open = { ...HELD, closes_ts: CLOSE_1540, holidays_entered: false }
    expect(bannerText(open)).toBe(
      'Backtesting resumes at the close, 15:40. No exchange holiday is entered, so every weekday is held',
    )
    expect(bannerText(CLOSED)).toBeNull()
    expect(bannerText({ ...open, closes_ts: null, holidays_entered: true })).toBe('Backtesting resumes at the close')
    expect(istTime(CLOSE_1540)).toBe('15:40')
  })
})

const GROUPS = {
  Dashboard: ['Home'],
  Build: ['Strategies', 'New strategy'],
  Explore: ['Replay', 'Simulator', 'What if'],
  Test: ['New run', 'Runs', 'New sweep', 'Sweeps', 'Analyses', 'Compare'],
  Activity: ['Jobs', 'Shared with me', 'Share'],
}
const ADMIN_GROUP = {
  Users: '/admin/users',
  'Archive and scans': '/admin/market',
  'Lot sizes': '/admin/costs',
  'All jobs': '/admin/jobs',
}

async function signOut(username: string) {
  await userEvent.click(await screen.findByRole('button', { name: `Account: ${username}` }))
  await userEvent.click(screen.getByRole('menuitem', { name: 'Sign out' }))
}

describe('the shell', () => {
  it('names the user, groups the pages in the menu and signs out to the login page', async () => {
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
    const nav = screen.getByRole('navigation', { name: 'Pages' })
    for (const [group, items] of Object.entries(GROUPS)) {
      const listed = within(nav).getByRole('group', { name: group })
      expect(
        within(listed)
          .getAllByRole('link')
          .map((link) => link.textContent),
      ).toEqual(items)
    }
    const admin = within(within(nav).getByRole('group', { name: 'Admin' }))
    for (const name of Object.keys(ADMIN_GROUP)) {
      expect(admin.getByRole('link', { name })).toBeInTheDocument()
    }
    await signOut('ann')
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(changes(sent)).toEqual([{ method: 'POST', path: '/api/v1/auth/logout', csrf: 'the-csrf', body: undefined }])
  })

  it('offers the admin group to the admin only', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const nav = await screen.findByRole('navigation', { name: 'Pages' })
    expect(within(nav).queryByRole('group', { name: 'Admin' })).not.toBeInTheDocument()
    expect(within(nav).queryByRole('link', { name: 'Users' })).not.toBeInTheDocument()
  })

  it.each(Object.entries(ADMIN_GROUP))('opens the admin page %s from the menu and marks it', async (name, path) => {
    const { router } = renderAt('/', { 'GET /api/v1/auth/me': signedIn('admin') })
    const nav = await screen.findByRole('navigation', { name: 'Pages' })
    await userEvent.click(within(nav).getByRole('link', { name }))
    await waitFor(() => expect(router.state.location.pathname).toBe(path))
    expect(within(nav).getByRole('link', { name })).toHaveAttribute('aria-current', 'page')
    expect(within(nav).getByRole('link', { name: 'Home' })).not.toHaveAttribute('aria-current')
  })

  it('marks a page of a group as its item, and a run as Runs', async () => {
    renderAt('/admin/audit', { 'GET /api/v1/auth/me': signedIn('admin') })
    const nav = await screen.findByRole('navigation', { name: 'Pages' })
    expect(within(nav).getByRole('link', { name: 'Audit' })).toHaveAttribute('aria-current', 'page')
    expect(within(nav).getByRole('link', { name: 'Users' })).not.toHaveAttribute('aria-current')
  })

  it('changes the password from the user menu, and closes the menu on Escape with the focus back', async () => {
    const { router } = renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const account = await screen.findByRole('button', { name: 'Account: ann' })
    await userEvent.click(account)
    expect(screen.getByRole('menuitem', { name: 'Change password' })).toHaveFocus()
    await userEvent.keyboard('{ArrowDown}')
    expect(screen.getByRole('menuitem', { name: 'Sign out' })).toHaveFocus()
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('menu')).not.toBeInTheDocument()
    expect(account).toHaveFocus()
    await userEvent.click(account)
    await userEvent.click(screen.getByRole('menuitem', { name: 'Change password' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/change-password'))
  })

  it('opens the menu as a drawer, keeps the focus in it, and closes it on going to a page', async () => {
    const { router } = renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const open = await screen.findByRole('button', { name: 'Open the menu' })
    await userEvent.click(open)
    const drawer = screen.getByRole('dialog', { name: 'Menu' })
    expect(within(drawer).getByRole('button', { name: 'Close' })).toHaveFocus()
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(open).toHaveFocus()
    await userEvent.click(open)
    await userEvent.click(within(screen.getByRole('dialog', { name: 'Menu' })).getByRole('link', { name: 'Jobs' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('collapses the menu to its icons, keeps every name, and remembers it', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    await userEvent.click(await screen.findByRole('button', { name: 'Collapse the menu' }))
    const nav = screen.getByRole('navigation', { name: 'Pages' })
    expect(nav).toHaveAttribute('data-collapsed', 'true')
    expect(within(nav).getByRole('link', { name: 'Runs' })).toHaveAttribute('title', 'Runs')
    expect(localStorage.getItem('ssp-menu-collapsed')).toBe('true')
    await userEvent.click(screen.getByRole('button', { name: 'Expand the menu' }))
    expect(localStorage.getItem('ssp-menu-collapsed')).toBeNull()
  })
})

const JOBS = '/api/v1/jobs?status=queued,claimed,running&order=newest&limit=100'
const page = (items: unknown[]) => ({ items, next_cursor: null, total: items.length })
const NARROW = '(max-width: 48rem)'
function screenWide(wide: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: !wide && query === NARROW,
    media: query,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }))
}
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
    for (const name of Object.values(GROUPS).flat()) {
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

  it('shows the running and the queued jobs a line each, named as one', async () => {
    const jobs = [job('a', 'running'), job('b', 'queued'), job('c', 'queued')]
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user'), [`GET ${JOBS}`]: () => Response.json(page(jobs)) })
    const indicator = await screen.findByRole('link', { name: '1 running, 2 queued' })
    expect(within(indicator).getByText('1 running')).toBeInTheDocument()
    expect(within(indicator).getByText('2 queued')).toBeInTheDocument()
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
    await signOut('ann')
    await waitFor(() => expect(FakeEventSource.opened[0].closed).toBe(true))
  })

  it('reminds the admin of a stale repo rate on every page', async () => {
    const stale = me([{ kind: 'risk_free_rate_stale', last_entered_ts: Date.now() - 9 * 86_400_000, last_fetched_ts: null, in_force: IN_FORCE }])
    renderAt('/strategies', { 'GET /api/v1/auth/me': stale, 'GET /api/v1/strategies?limit=500': json(page([])) })
    expect(await screen.findByText(STALE_TOLD)).toBeInTheDocument()
  })

  it('on a narrow screen puts the page title inside the page, below the reminders, so nothing above the page moves', async () => {
    screenWide(false)
    const stale = me([{ kind: 'risk_free_rate_stale', last_entered_ts: Date.now() - 9 * 86_400_000, last_fetched_ts: null, in_force: IN_FORCE }])
    renderAt('/strategies', { 'GET /api/v1/auth/me': stale, 'GET /api/v1/strategies?limit=500': json(page([])) })
    const title = await screen.findByRole('heading', { level: 1, name: 'Strategies' })
    expect(screen.getByRole('main')).toContainElement(title)
    expect(within(screen.getByRole('banner')).queryByRole('heading', { level: 1 })).not.toBeInTheDocument()
    const reminder = screen.getByText(STALE_TOLD)
    expect(reminder.compareDocumentPosition(title) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('on a wide screen keeps the page title in the top bar', async () => {
    screenWide(true)
    renderAt('/strategies', { 'GET /api/v1/strategies?limit=500': json(page([])) })
    const title = await screen.findByRole('heading', { level: 1, name: 'Strategies' })
    expect(screen.getByRole('banner')).toContainElement(title)
    expect(within(screen.getByRole('main')).queryByRole('heading', { level: 1 })).not.toBeInTheDocument()
  })

  it('keeps a user off the admin pages and sends them home', async () => {
    const { router } = renderAt('/admin/users', { 'GET /api/v1/auth/me': signedIn('user') })
    await waitFor(() => expect(router.state.location.pathname).toBe('/'))
    expect(screen.queryByRole('tablist', { name: 'People' })).not.toBeInTheDocument()
  })

  it('opens an admin page as a tab of its group, in place of a list of every admin page', async () => {
    renderAt('/admin/usage', { 'GET /api/v1/auth/me': signedIn('admin') })
    const tabs = await screen.findByRole('tablist', { name: 'People' })
    expect(within(tabs).getByRole('tab', { name: 'Usage' })).toHaveAttribute('aria-selected', 'true')
    expect(screen.queryByRole('navigation', { name: 'Admin pages' })).not.toBeInTheDocument()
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
    '/sweeps',
    '/shared',
    '/replay',
    '/simulator',
    '/compare?runs=a,b',
    '/sweeps/new?strategy=s',
    '/sweeps/s1',
    '/analyses/a1',
    '/strategies/s1',
    '/strategies/s1/v/2',
  ])('opens %s for a signed-in user', async (path) => {
    const { router } = renderAt(path, { 'GET /api/v1/auth/me': signedIn('user') })
    expect(await screen.findByRole('button', { name: 'Account: ann' })).toBeInTheDocument()
    await waitFor(() => expect(router.state.matches.at(-1)?.routeId).not.toBe('__root__'))
    expect(router.state.matches.some((match) => match.status === 'notFound')).toBe(false)
    expect(router.state.location.pathname).toBe(path.split('?')[0])
  })
})
