import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt, signedIn } from '../../support/routed'
import { json } from './serve'

const GROUPS = {
  People: [
    ['/admin/users', 'Users'],
    ['/admin/usage', 'Usage'],
    ['/admin/audit', 'Audit'],
  ],
  'Market data': [
    ['/admin/market', 'Archive and scans'],
    ['/admin/lot-days', 'Lots by day'],
    ['/admin/storage', 'Store'],
    ['/admin/holidays', 'Holidays'],
    ['/admin/special-sessions', 'Special sessions'],
    ['/admin/events', 'Events'],
  ],
  'Costs and rates': [
    ['/admin/costs', 'Lot sizes'],
    ['/admin/costs/splits', 'Splits, bonuses and rights'],
    ['/admin/costs/charges', 'Charges'],
    ['/admin/costs/sessions', 'Sessions'],
    ['/admin/costs/plans', 'Brokerage plans'],
    ['/admin/costs/freezes', 'Freeze quantities'],
    ['/admin/rates', 'Repo rate'],
  ],
  System: [
    ['/admin/jobs', 'All jobs'],
    ['/admin/settings', 'Settings'],
    ['/admin/claude', 'Claude connections'],
    ['/admin/health', 'Service health'],
  ],
} as const

const EVERY_PAGE = Object.entries(GROUPS).flatMap(([group, tabs]) =>
  tabs.map(([path, tab]) => [path, group, tab, tabs.map(([, name]) => name)] as const),
)

describe('the admin pages', () => {
  it.each(EVERY_PAGE)('opens %s on %s with its tab %s chosen', async (path, group, tab, names) => {
    renderAt(path, {})
    expect(await screen.findByRole('heading', { level: 1, name: tab })).toBeInTheDocument()
    expect(within(screen.getByRole('navigation', { name: 'Breadcrumb' })).getByRole('link', { name: group })).toBeInTheDocument()
    const tabs = screen.getByRole('tablist', { name: group })
    expect(within(tabs).getByRole('tab', { name: tab })).toHaveAttribute('aria-selected', 'true')
    expect(within(tabs).getAllByRole('tab').map((each) => each.textContent)).toEqual(names)
    expect(screen.getByRole('tabpanel', { name: tab })).toBeInTheDocument()
    expect(screen.queryByRole('navigation', { name: 'Admin pages' })).not.toBeInTheDocument()
  })

  it('goes to a tab by its own path, so a reload or a bookmark opens it again', async () => {
    const { router } = renderAt('/admin/users', {})
    await userEvent.click(await screen.findByRole('tab', { name: 'Usage' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/admin/usage'))
    expect(await screen.findByRole('region', { name: 'Usage' })).toBeInTheDocument()
    expect(screen.getByRole('tab', { name: 'Usage' })).toHaveAttribute('aria-selected', 'true')
  })

  it('moves along the tabs with the arrow keys and keeps the focus on the chosen tab', async () => {
    const { router } = renderAt('/admin/jobs', {})
    const first = await screen.findByRole('tab', { name: 'All jobs' })
    first.focus()
    await userEvent.keyboard('{ArrowRight}')
    await waitFor(() => expect(router.state.location.pathname).toBe('/admin/settings'))
    expect(screen.getByRole('tab', { name: 'Settings' })).toHaveFocus()
    await userEvent.keyboard('{ArrowLeft}{ArrowLeft}')
    await waitFor(() => expect(router.state.location.pathname).toBe('/admin/health'))
    expect(screen.getByRole('tab', { name: 'Service health' })).toHaveFocus()
  })

  it('opens the lot sizes from the menu item Lot sizes and the repo rate from its tab', async () => {
    const { router } = renderAt('/', {})
    const nav = await screen.findByRole('navigation', { name: 'Pages' })
    await userEvent.click(within(nav).getByRole('link', { name: 'Lot sizes' }))
    expect(await screen.findByRole('tab', { name: 'Lot sizes' })).toHaveAttribute('aria-selected', 'true')
    await userEvent.click(screen.getByRole('tab', { name: 'Repo rate' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/admin/rates'))
    expect(await screen.findByRole('heading', { name: 'The RBI repo rate' })).toBeInTheDocument()
    expect(within(nav).getByRole('link', { name: 'Repo rate' })).toHaveAttribute('aria-current', 'page')
  })

  it('keeps a user who is not the admin off every admin page', async () => {
    const { router } = renderAt('/admin/health', { 'GET /api/v1/auth/me': signedIn('user') })
    await waitFor(() => expect(router.state.location.pathname).toBe('/'))
    expect(screen.queryByRole('tablist', { name: 'System' })).not.toBeInTheDocument()
  })
})

describe('the service health tab', () => {
  it('says what the service and its database answer, and the version', async () => {
    renderAt('/admin/health', { 'GET /health': json({ status: 'ok', db: 'unreachable', version: '0.1.1' }) })
    const health = await screen.findByRole('region', { name: 'Service health' })
    expect(await within(health).findByText('Service: ok')).toBeInTheDocument()
    expect(within(health).getByText('Database: unreachable')).toBeInTheDocument()
    expect(within(health).getByText('Version 0.1.1')).toBeInTheDocument()
  })

  it('shows an unconfigured service and database as they are', async () => {
    renderAt('/admin/health', { 'GET /health': json({ status: 'unconfigured', db: 'unconfigured', version: '0.1.0' }) })
    expect(await screen.findByText('Service: unconfigured')).toBeInTheDocument()
    expect(screen.getByText('Database: unconfigured')).toBeInTheDocument()
  })

  it('says the service is unreachable when it does not answer, or answers a failure', async () => {
    renderAt('/admin/health', { 'GET /health': json({ error: { code: 'down', message: 'down' } }, 503) })
    expect(await screen.findByText('Service unreachable')).toBeInTheDocument()
    cleanup()
    renderAt('/admin/health', {
      'GET /health': () => {
        throw new TypeError('Failed to fetch')
      },
    })
    expect(await screen.findByText('Service unreachable')).toBeInTheDocument()
  })
})
