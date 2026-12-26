import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

const page = (items: unknown[]) => ({ items, next_cursor: null, total: items.length })
const RUNS = 'GET /api/v1/runs?limit=500'
const SWEEPS = 'GET /api/v1/sweeps?limit=500'
const STRATEGIES = 'GET /api/v1/strategies?limit=500'
const ANALYSES = 'GET /api/v1/analyses?limit=500'
const NAMED = {
  [RUNS]: json(
    page([
      { id: 'r1', name: 'NIFTY 4-leg', strategy: { id: 's1', name: 'wings', version: 2 }, date_from: '2026-07-23', date_to: '2026-11-20', status: 'done' },
    ]),
  ),
  [SWEEPS]: json(page([{ id: 'w1', status: 'done', strategy: { id: 's1', name: 'wings', version: 2 }, run_fields: { name: 'stop sweep' } }])),
  [STRATEGIES]: json(page([{ id: 's1', name: 'wings', latest_version: 2, archived: false, copied_from: null }])),
  [ANALYSES]: json(
    page([
      { id: 'an1', kind: 'monte_carlo', status: 'done', subject_kind: 'run', subjects: [{ id: 'r1', name: 'NIFTY 4-leg' }] },
      { id: 'an2', kind: 'full', status: 'done', subject_kind: 'sweep', subjects: [{ id: 'w9', name: null }] },
    ]),
  ),
}

function results() {
  return within(screen.getByRole('listbox', { name: 'Results' }))
}

function options() {
  return results()
    .queryAllByRole('option')
    .map((option) => option.textContent ?? '')
}

function field() {
  return screen.getByRole('combobox', { name: 'Search pages and results' })
}

async function opened(keys = '{Control>}k{/Control}') {
  await screen.findByRole('navigation', { name: 'Pages' })
  await userEvent.keyboard(keys)
  return screen.findByRole('dialog', { name: 'Search' })
}

describe('search (navigation-overhaul.md §2.2)', () => {
  it('opens on Ctrl K and on Cmd K, with the field focused, and closes on Escape', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const dialog = await opened()
    expect(within(dialog).getByRole('combobox', { name: 'Search pages and results' })).toHaveFocus()
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('dialog', { name: 'Search' })).not.toBeInTheDocument()
    expect(await opened('{Meta>}k{/Meta}')).toBeInTheDocument()
  })

  it('opens from the button in the top bar, which names its keys', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    const button = await screen.findByRole('button', { name: 'Search' })
    expect(button).toHaveAttribute('aria-keyshortcuts', 'Control+K Meta+K')
    await userEvent.click(button)
    expect(await screen.findByRole('dialog', { name: 'Search' })).toBeInTheDocument()
  })

  it('lists every page a plain user may open and no admin page', async () => {
    renderAt('/jobs', { 'GET /api/v1/auth/me': signedIn('user'), ...NAMED })
    await opened()
    const listed = options()
    for (const name of ['Home', 'New strategy', 'Runs', 'Replay', 'Shared with me', 'Change password']) {
      expect(listed.some((text) => text.startsWith(name)), name).toBe(true)
    }
    await userEvent.keyboard('plans')
    expect(results().queryByRole('option', { name: /Brokerage plans/ })).not.toBeInTheDocument()
    await userEvent.clear(field())
    await userEvent.keyboard('admin')
    expect(options()).toEqual([])
    expect(screen.getByText('Nothing matches "admin"')).toBeInTheDocument()
  })

  it('finds an admin page for the admin, and opens it', async () => {
    const { router } = renderAt('/jobs', { 'GET /api/v1/auth/me': signedIn('admin'), ...NAMED })
    await opened()
    await userEvent.keyboard('brokerage')
    expect(options()).toEqual(['Brokerage plansCosts and rates'])
    await userEvent.keyboard('{Enter}')
    await waitFor(() => expect(router.state.location.pathname).toBe('/admin/costs/plans'))
    expect(screen.queryByRole('dialog', { name: 'Search' })).not.toBeInTheDocument()
  })

  it('finds analyses by their kind and their subject, and opens one', async () => {
    const { router } = renderAt('/jobs', { 'GET /api/v1/auth/me': signedIn('user'), ...NAMED })
    await opened()
    await userEvent.keyboard('4-leg')
    await waitFor(() => expect(options()).toEqual(['NIFTY 4-legRun of wings, version 2', 'Monte CarloAnalysis of NIFTY 4-leg']))
    await userEvent.clear(field())
    await userEvent.keyboard('removed')
    expect(options()).toEqual(['The full suiteAnalysis of a sweep since removed'])
    await userEvent.keyboard('{Enter}')
    await waitFor(() => expect(router.state.location.pathname).toBe('/analyses/an2'))
  })

  it('finds runs, sweeps and strategies by name, read from their lists once it opens', async () => {
    const { sent, router } = renderAt('/shared', { 'GET /api/v1/auth/me': signedIn('user'), ...NAMED })
    await screen.findByRole('navigation', { name: 'Pages' })
    expect(sent.some((each) => each.path === '/api/v1/sweeps?limit=500' || each.path === '/api/v1/analyses?limit=500')).toBe(false)
    await opened()
    await userEvent.keyboard('wings')
    await waitFor(() => expect(options()).toEqual(['NIFTY 4-legRun of wings, version 2', 'stop sweepSweep of wings, version 2', 'wingsStrategy']))
    await userEvent.keyboard('{ArrowDown}')
    const chosen = results().getByRole('option', { selected: true })
    expect(chosen).toHaveTextContent('stop sweep')
    expect(field()).toHaveAttribute('aria-activedescendant', chosen.id)
    await userEvent.keyboard('{ArrowDown}{ArrowDown}{ArrowUp}{Enter}')
    await waitFor(() => expect(router.state.location.pathname).toBe('/strategies/s1'))
  })

  it('opens a result on a click', async () => {
    const { router } = renderAt('/jobs', { 'GET /api/v1/auth/me': signedIn('user'), ...NAMED })
    await opened()
    await userEvent.keyboard('4-leg')
    await waitFor(() => expect(options()).toHaveLength(2))
    await userEvent.click(results().getByRole('option', { name: /^NIFTY 4-leg/ }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/r1'))
  })

  it('names the group a page stands in, and finds its pages by it', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    await opened()
    await userEvent.keyboard('explore')
    expect(options()).toEqual(['ReplayExplore', 'SimulatorExplore', 'What ifExplore'])
  })

  it('says what it could not read, and still finds the pages', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': signedIn('user') })
    await opened()
    expect(await screen.findByText('Runs, sweeps, strategies and analyses could not be read: not found')).toBeInTheDocument()
    await userEvent.keyboard('jobs')
    expect(options()).toEqual(['JobsActivity'])
  })
})
