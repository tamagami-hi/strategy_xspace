import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt, signedIn } from '../../support/routed'

const PLAIN = {
  Dashboard: ['Home'],
  Build: ['Strategies', 'New strategy'],
  Explore: ['Replay', 'Simulator', 'What if'],
  Test: ['New run', 'Runs', 'New sweep', 'Sweeps', 'Analyses', 'Compare'],
  Activity: ['Jobs', 'Shared with me', 'Share'],
}
const ADMIN = {
  People: ['Users', 'Usage', 'Audit'],
  'Market data': ['Archive and scans', 'Lots by day', 'Store', 'Holidays', 'Special sessions', 'Events'],
  'Costs and rates': ['Lot sizes', 'Splits, bonuses and rights', 'Charges', 'Sessions', 'Brokerage plans', 'Freeze quantities', 'Repo rate'],
  System: ['All jobs', 'Settings', 'Claude connections', 'Service health'],
}
const HELP = { Help: ['Docs'] }
const ACCOUNT = { Account: ['Change password'] }
const ADMIN_ORDER = ['Dashboard', 'Build', 'Explore', 'Test', 'Activity', 'Admin', 'People', 'Market data', 'Costs and rates', 'System', 'Help', 'Account']
const PLAIN_ORDER = ['Dashboard', 'Build', 'Explore', 'Test', 'Activity', 'Help', 'Account']
const ADMIN_PATHS = {
  Users: '/admin/users',
  Usage: '/admin/usage',
  Audit: '/admin/audit',
  'Archive and scans': '/admin/market',
  'Lots by day': '/admin/lot-days',
  Store: '/admin/storage',
  Holidays: '/admin/holidays',
  'Special sessions': '/admin/special-sessions',
  Events: '/admin/events',
  'Lot sizes': '/admin/costs',
  'Splits, bonuses and rights': '/admin/costs/splits',
  Charges: '/admin/costs/charges',
  Sessions: '/admin/costs/sessions',
  'Brokerage plans': '/admin/costs/plans',
  'Freeze quantities': '/admin/costs/freezes',
  'Repo rate': '/admin/rates',
  'All jobs': '/admin/jobs',
  Settings: '/admin/settings',
  'Claude connections': '/admin/claude',
  'Service health': '/admin/health',
}

function names(nav: HTMLElement, group: string) {
  return within(within(nav).getByRole('group', { name: group }))
    .getAllByRole('link')
    .map((link) => link.textContent)
}

function groupOrder(nav: HTMLElement) {
  return within(nav)
    .getAllByRole('group')
    .map((group) => group.getAttribute('aria-label') ?? document.getElementById(group.getAttribute('aria-labelledby') ?? '')?.textContent)
}

async function menu() {
  return screen.findByRole('navigation', { name: 'Pages' })
}

describe('the side menu holds every page (navigation-overhaul.md §2.1)', () => {
  it('lists every page in its group for the admin, each admin page its own entry', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('admin') })
    const nav = await menu()
    for (const [group, items] of Object.entries({ ...PLAIN, ...ADMIN, ...HELP, ...ACCOUNT })) {
      expect(names(nav, group), group).toEqual(items)
    }
    expect(within(nav).getByRole('group', { name: 'Admin' })).toBeInTheDocument()
    for (const [name, path] of Object.entries(ADMIN_PATHS)) {
      expect(within(nav).getByRole('link', { name }), name).toHaveAttribute('href', path)
    }
  })

  it('gives a plain user every page but the admin ones', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const nav = await menu()
    for (const [group, items] of Object.entries({ ...PLAIN, ...HELP, ...ACCOUNT })) {
      expect(names(nav, group), group).toEqual(items)
    }
    expect(within(nav).queryByRole('group', { name: 'Admin' })).not.toBeInTheDocument()
    for (const name of Object.keys(ADMIN_PATHS)) {
      expect(within(nav).queryByRole('link', { name })).not.toBeInTheDocument()
    }
  })

  it.each([
    ['admin', ADMIN_ORDER],
    ['user', PLAIN_ORDER],
  ] as const)('puts Help with the docs just before Account for the %s', async (role, order) => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn(role) })
    const nav = await menu()
    expect(groupOrder(nav)).toEqual(order)
    expect(within(nav).getByRole('link', { name: 'Docs' })).toHaveAttribute('href', '/docs')
  })

  it('opens New strategy, New run and New sweep from the top of the menu', async () => {
    const { router } = renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const quick = await screen.findByRole('group', { name: 'New' })
    expect(within(quick).getAllByRole('link').map((link) => [link.textContent, link.getAttribute('href')])).toEqual([
      ['Strategy', '/strategies/new'],
      ['Run', '/runs/new'],
      ['Sweep', '/sweeps/new'],
    ])
    await userEvent.click(within(quick).getByRole('link', { name: 'Sweep' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/sweeps/new'))
  })

  it.each([
    ['/runs/new', 'New run'],
    ['/runs/r1', 'Runs'],
    ['/strategies/new', 'New strategy'],
    ['/strategies/s1/v/2', 'Strategies'],
    ['/admin/costs/plans', 'Brokerage plans'],
    ['/admin/costs', 'Lot sizes'],
    ['/admin/users/u2', 'Users'],
    ['/change-password', 'Change password'],
    ['/docs', 'Docs'],
    ['/replay', 'Replay'],
    ['/simulator', 'Simulator'],
    ['/what-if', 'What if'],
  ])('marks at %s the one entry %s', async (path, name) => {
    renderAt(path, { 'GET /api/v1/auth/me': signedIn('admin') })
    const nav = await menu()
    await waitFor(() => expect(within(nav).getByRole('link', { name })).toHaveAttribute('aria-current', 'page'))
    expect(within(nav).getAllByRole('link').filter((link) => link.getAttribute('aria-current') === 'page')).toHaveLength(1)
  })

  it('folds a group, keeps it folded on the next visit, and unfolds it', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('admin') })
    const nav = await menu()
    const test = within(nav).getByRole('button', { name: 'Test' })
    expect(test).toHaveAttribute('aria-expanded', 'true')
    await userEvent.click(test)
    expect(test).toHaveAttribute('aria-expanded', 'false')
    expect(within(nav).queryByRole('link', { name: 'Runs' })).not.toBeInTheDocument()
    await userEvent.click(within(nav).getByRole('button', { name: 'Costs and rates' }))
    expect(within(nav).queryByRole('link', { name: 'Charges' })).not.toBeInTheDocument()
    expect(JSON.parse(localStorage.getItem('ssp-menu-folded') ?? '[]')).toEqual(['Test', 'Costs and rates'])
    cleanup()
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('admin') })
    const again = await menu()
    expect(within(again).getByRole('button', { name: 'Test' })).toHaveAttribute('aria-expanded', 'false')
    expect(within(again).getByRole('link', { name: 'Users' })).toBeInTheDocument()
    await userEvent.click(within(again).getByRole('button', { name: 'Test' }))
    expect(within(again).getByRole('link', { name: 'Runs' })).toBeInTheDocument()
    expect(JSON.parse(localStorage.getItem('ssp-menu-folded') ?? '[]')).toEqual(['Costs and rates'])
    localStorage.clear()
  })

  it('keeps Test folded for who folded it before Explore was there, which starts open', async () => {
    localStorage.setItem('ssp-menu-folded', JSON.stringify(['Test']))
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const nav = await menu()
    expect(within(nav).getByRole('button', { name: 'Test' })).toHaveAttribute('aria-expanded', 'false')
    expect(within(nav).getByRole('button', { name: 'Explore' })).toHaveAttribute('aria-expanded', 'true')
    expect(within(nav).getByRole('link', { name: 'Simulator' })).toBeVisible()
    localStorage.clear()
  })

  it('shows every entry while the menu is folded to its icons, whatever the groups', async () => {
    localStorage.setItem('ssp-menu-folded', JSON.stringify(['Test']))
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    await userEvent.click(await screen.findByRole('button', { name: 'Collapse the menu' }))
    const nav = screen.getByRole('navigation', { name: 'Pages' })
    expect(within(nav).getByRole('link', { name: 'Runs' })).toHaveAttribute('title', 'Runs')
    expect(within(nav).queryByRole('button', { name: 'Test' })).not.toBeInTheDocument()
    localStorage.clear()
  })

  it('reads a stored fold that is not a list of names as nothing folded', async () => {
    localStorage.setItem('ssp-menu-folded', '{"Test": true}')
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const nav = await menu()
    expect(within(nav).getByRole('button', { name: 'Test' })).toHaveAttribute('aria-expanded', 'true')
    localStorage.clear()
  })
})
