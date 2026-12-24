import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { forgetKept } from '../../../src/pages/shell/kept'
import { CATALOGUE } from '../../builder/catalogue'
import { json } from '../admin/serve'
import { page } from '../runs/fixtures'
import { RANGE, SETUP, strategyRoutes } from '../runs/setupFixtures'
import { renderAt } from '../../support/routed'

const SETUP_ROUTES = {
  ...strategyRoutes(),
  [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
}

function menuLink(name: string) {
  return within(screen.getByRole('navigation', { name: 'Pages' })).getByRole('link', { name })
}

async function via(name: string, router: { state: { location: { pathname: string } } }, path: string) {
  await userEvent.click(menuLink(name))
  await waitFor(() => expect(router.state.location.pathname).toBe(path))
}

describe('a page keeps what was left on it across navigation', () => {
  it('returns to a half-filled run setup through the side menu', async () => {
    const { router } = renderAt(SETUP, SETUP_ROUTES)
    await userEvent.type(await screen.findByLabelText('Capital, ₹'), '500000')
    await userEvent.type(screen.getByLabelText('Benchmark Sharpe, annualised'), '1.5')
    await via('Runs', router, '/runs')
    expect(menuLink('New run')).toHaveAttribute('href', SETUP)
    await via('New run', router, '/runs/new')
    expect(router.state.location.search).toEqual({ strategy: 's1', version: 1 })
    expect(await screen.findByLabelText('Capital, ₹')).toHaveValue('500000')
    expect(screen.getByLabelText('Benchmark Sharpe, annualised')).toHaveValue('1.5')
  })

  it('starts the next run of the strategy from a fresh form once a run is started', async () => {
    const { router } = renderAt(SETUP, {
      ...SETUP_ROUTES,
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
      'GET /api/v1/jobs?limit=100': json(page([])),
    })
    await userEvent.type(await screen.findByLabelText('Capital, ₹'), '500000')
    await userEvent.type(screen.getByLabelText('Benchmark Sharpe, annualised'), '1.5')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Start' })).toBeEnabled())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    await via('New run', router, '/runs/new')
    expect(await screen.findByLabelText('Capital, ₹')).toHaveValue('')
    expect(screen.getByLabelText('Benchmark Sharpe, annualised')).toHaveValue('')
  })

  it("shows the other source's box as it was left, ticked, and a fresh form's unticked (PRJ-25)", async () => {
    const held = structuredClone(CATALOGUE)
    const nifty = held.underlyings.find((entry) => entry.name === 'NIFTY')
    Object.assign(nifty ?? {}, { sources: ['seconds', 'minutes'], minute_instruments: ['options'] })
    const { router, sent } = renderAt(SETUP, {
      ...SETUP_ROUTES,
      [`GET /api/v1/market/underlyings${RANGE}`]: json(held),
      'POST /api/v1/runs': json({ run_id: 'r1', job_id: 'j1', position_in_queue: 0, starts_after_ts: null }, 202),
      'GET /api/v1/jobs?limit=100': json(page([])),
    })
    const box = () => screen.findByRole('checkbox', { name: 'Run the days only the candles hold too, on minute candles' })
    expect(await box()).not.toBeChecked()
    await userEvent.click(await box())
    await via('Runs', router, '/runs')
    await via('New run', router, '/runs/new')
    expect(await box()).toBeChecked()
    await userEvent.click(await box())
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/jobs'))
    expect(sent.find((each) => each.method === 'POST')?.body).toMatchObject({ data_mode: 'per_second' })
    await via('New run', router, '/runs/new')
    expect(await box()).not.toBeChecked()
  })

  it('follows a link that carries its own search, not the address kept', async () => {
    const { router } = renderAt(SETUP, SETUP_ROUTES)
    await userEvent.type(await screen.findByLabelText('Capital, ₹'), '500000')
    await via('Runs', router, '/runs')
    await act(() => router.navigate({ to: '/runs/new', search: { strategy: '' } }))
    expect(await screen.findByRole('heading', { name: 'New run' })).toBeInTheDocument()
    expect(screen.queryByLabelText('Capital, ₹')).not.toBeInTheDocument()
  })

  it('returns to a new strategy half drafted', async () => {
    const { router } = renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    await userEvent.type(await screen.findByLabelText('Name'), 'wings')
    await via('Strategies', router, '/strategies')
    await via('New strategy', router, '/strategies/new')
    expect(await screen.findByLabelText('Name')).toHaveValue('wings')
  })

  it('forgets the draft once it is saved as version 1', async () => {
    const { router } = renderAt('/strategies/new', {
      ...SETUP_ROUTES,
      'POST /api/v1/strategies': json({ id: 's1', version: 1 }, 201),
    })
    const [nifty] = await screen.findAllByRole('radio', { name: 'NIFTY' })
    await userEvent.click(nifty)
    await userEvent.type(screen.getByLabelText('Name'), 'wings')
    await userEvent.click(screen.getByRole('button', { name: 'Save as version 1' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/new'))
    await via('New strategy', router, '/strategies/new')
    expect(await screen.findByLabelText('Name')).toHaveValue('')
  })

  it("keeps an admin page's filters", async () => {
    const { router } = renderAt('/admin/jobs', {
      'GET /api/v1/admin/jobs?limit=100': json(page([])),
      'GET /api/v1/admin/jobs?limit=100&status=queued': json(page([])),
    })
    await userEvent.selectOptions(await screen.findByLabelText('Status'), 'queued')
    await via('Audit', router, '/admin/audit')
    await userEvent.type(await screen.findByLabelText('Action'), 'sign_in')
    await via('All jobs', router, '/admin/jobs')
    expect(await screen.findByLabelText('Status')).toHaveValue('queued')
    await via('Audit', router, '/admin/audit')
    expect(await screen.findByLabelText('Action')).toHaveValue('sign_in')
  })

  it('forgets every page and address it kept when the session is forgotten', async () => {
    const { router } = renderAt(SETUP, SETUP_ROUTES)
    await userEvent.type(await screen.findByLabelText('Capital, ₹'), '500000')
    await via('Runs', router, '/runs')
    act(() => forgetKept())
    expect(menuLink('New run')).toHaveAttribute('href', '/runs/new')
    await act(() => router.navigate({ to: '/runs/new', search: { strategy: 's1', version: 1 } }))
    expect(await screen.findByLabelText('Capital, ₹')).toHaveValue('')
  })
})
