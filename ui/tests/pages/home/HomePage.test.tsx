import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { CLOSE_1540, JOBS_PATH, RUNS_PATH, SHARED_PATH, STRATEGIES_PATH, job, page, run, shared } from '../runs/fixtures'
import { renderAt } from '../../support/routed'

const EMPTY = {
  [JOBS_PATH]: json(page([])),
  [RUNS_PATH]: json(page([])),
  [SHARED_PATH]: json(page([])),
  [STRATEGIES_PATH]: json(page([])),
}

function strategy(id: string, updated: number) {
  return { id, name: `strategy ${id}`, latest_version: 1, updated_ts: updated, runs: 0, copied_from: null }
}

function renderHome(routes: Parameters<typeof renderAt>[1] = {}) {
  return renderAt('/', { ...EMPTY, ...routes })
}

describe('HomePage', () => {
  it('shows a healthy service and database with the version, at the foot of the page', async () => {
    renderHome({ 'GET /health': json({ status: 'ok', db: 'ok', version: '0.1.0' }) })
    expect(await screen.findByText('Service: ok')).toBeInTheDocument()
    expect(screen.getByText('Database: ok')).toBeInTheDocument()
    expect(screen.getByText('Version 0.1.0')).toBeInTheDocument()
    const sections = within(screen.getByRole('region', { name: 'Home' })).getAllByRole('region')
    expect(sections.at(-1)).toHaveAccessibleName('Service health')
  })

  it('shows an unconfigured service and database as they are', async () => {
    renderHome({ 'GET /health': json({ status: 'unconfigured', db: 'unconfigured', version: '0.1.0' }) })
    expect(await screen.findByText('Service: unconfigured')).toBeInTheDocument()
    expect(screen.getByText('Database: unconfigured')).toBeInTheDocument()
  })

  it('says the service is unreachable when the request fails', async () => {
    renderHome({
      'GET /health': () => {
        throw new TypeError('Failed to fetch')
      },
    })
    expect(await screen.findByText('Service unreachable')).toBeInTheDocument()
  })

  it("lists the user's running and queued jobs with their progress and when held ones start", async () => {
    renderHome({
      [JOBS_PATH]: json(
        page([
          job('1', { status: 'done', progress: { days_total: 7, days_traded: 6 } }),
          job('2', { status: 'running', progress: { days_done: 3, days_total: 7 } }),
          job('3', { starts_after_ts: CLOSE_1540 }),
        ]),
      ),
    })
    const table = await screen.findByRole('table', { name: 'Running and queued' })
    const rows = within(table).getAllByRole('row').slice(1)
    expect(rows.map((row) => within(row).getAllByRole('cell').map((cell) => cell.textContent))).toEqual([
      ['Run', 'The run', 'queued', '', 'starts after 15:40'],
      ['Run', 'The run', 'running', '3 of 7 days', ''],
    ])
  })

  it('says when nothing is running or queued', async () => {
    renderHome({ [JOBS_PATH]: json(page([job('1', { status: 'done' })])) })
    expect(await screen.findByText('Nothing is running or queued')).toBeInTheDocument()
  })

  it('shows the last ten runs, newest first, each with its headline metrics and its basis', async () => {
    const runs = Array.from({ length: 12 }, (_, index) => run(`r${index + 1}`))
    renderHome({ [RUNS_PATH]: json(page(runs)) })
    const table = await screen.findByRole('table', { name: 'Last ten runs' })
    const rows = within(table).getAllByRole('row').slice(1)
    expect(rows).toHaveLength(10)
    expect(within(rows[0]).getByRole('link', { name: 'run r12' })).toHaveAttribute('href', '/runs/r12')
    expect(within(rows[9]).getByRole('link', { name: 'run r3' })).toBeInTheDocument()
    expect(rows[0]).toHaveTextContent('₹349.00 excl. brokerage, 7 days')
    expect(within(rows[0]).getByRole('cell', { name: '13' })).toBeInTheDocument()
    expect(rows[0]).toHaveTextContent('69.2% 13 trades')
  })

  it('shows the runs shared with the user, naming the owner', async () => {
    renderHome({ [SHARED_PATH]: json(page([shared('x1')])) })
    const table = await screen.findByRole('table', { name: 'Shared with you' })
    expect(within(table).getByRole('link', { name: 'shared x1' })).toHaveAttribute('href', '/runs/x1')
    expect(table).toHaveTextContent('bea')
  })

  it('shows the strategies edited most recently first, and only the five latest', async () => {
    const strategies = [1, 7, 3, 6, 2, 5, 4].map((updated) => strategy(`s${updated}`, updated))
    renderHome({ [STRATEGIES_PATH]: json(page(strategies)) })
    const table = await screen.findByRole('table', { name: 'Edited most recently' })
    const names = within(table).getAllByRole('link').map((link) => link.textContent)
    expect(names).toEqual(['strategy s7', 'strategy s6', 'strategy s5', 'strategy s4', 'strategy s3'])
    expect(within(table).getByRole('link', { name: 'strategy s7' })).toHaveAttribute('href', '/strategies/s7')
  })

  it('opens run setup from the new run button', async () => {
    const { router } = renderHome()
    await userEvent.click(await screen.findByRole('button', { name: 'New run' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/new'))
  })

  it("says which list could not be read and keeps the others", async () => {
    renderHome({
      [RUNS_PATH]: json({ error: { code: 'internal', message: 'the runs could not be read' } }, 500),
      [SHARED_PATH]: json(page([shared('x1')])),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the runs could not be read')
    expect(await screen.findByRole('link', { name: 'shared x1' })).toBeInTheDocument()
  })
})
