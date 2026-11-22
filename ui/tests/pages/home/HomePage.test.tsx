import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { CLOSE_1540, JOBS_PATH, RUNS_PATH, SHARED_PATH, STRATEGIES_PATH, job, page, run, shared } from '../runs/fixtures'
import { renderAt, signedIn } from '../../support/routed'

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

describe('the overview', () => {
  beforeEach(() => localStorage.clear())

  it("shows the admin the service's health with its version", async () => {
    renderHome({ 'GET /health': json({ status: 'ok', db: 'ok', version: '0.1.0' }) })
    const health = await screen.findByRole('region', { name: 'Service health' })
    expect(await within(health).findByText('Service: ok')).toBeInTheDocument()
    expect(within(health).getByText('Database: ok')).toBeInTheDocument()
    expect(within(health).getByText('Version 0.1.0')).toBeInTheDocument()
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

  it('shows a user who is not the admin no service health', async () => {
    renderHome({ 'GET /api/v1/auth/me': signedIn('user') })
    await screen.findByRole('region', { name: 'Latest results' })
    expect(screen.queryByRole('region', { name: 'Service health' })).not.toBeInTheDocument()
  })

  it("strips the user's running and queued jobs with their progress and when held ones start", async () => {
    renderHome({
      [JOBS_PATH]: json(
        page([
          job('1', { status: 'done', progress: { days_total: 7, days_traded: 6 } }),
          job('2', { status: 'running', progress: { days_done: 3, days_total: 7 } }),
          job('3', { starts_after_ts: CLOSE_1540 }),
        ]),
      ),
    })
    const strip = await screen.findByRole('list', { name: 'Running and queued' })
    expect(within(strip).getAllByRole('listitem').map((row) => row.textContent)).toEqual([
      'RunThe runqueuedstarts after 15:40',
      'RunThe runrunning3 of 7 days',
    ])
  })

  it('says when nothing is running or queued', async () => {
    renderHome({ [JOBS_PATH]: json(page([job('1', { status: 'done' })])) })
    expect(await screen.findByText('Nothing is running or queued')).toBeInTheDocument()
  })

  it('shows the latest finished runs as cards, newest first, each with the eight headline numbers and its equity', async () => {
    const runs = Array.from({ length: 8 }, (_, index) => run(`r${index + 1}`))
    renderHome({
      [RUNS_PATH]: json(page([...runs, run('r9', { status: 'running', metrics: null })])),
      'GET /api/v1/runs/r8/equity?adjustment=base': json({
        view: 'base',
        resolution: 'day',
        points: [
          { date: '2026-10-19', equity_paise: 100 },
          { date: '2026-10-20', equity_paise: 400 },
        ],
      }),
    })
    const latest = await screen.findByRole('region', { name: 'Latest results' })
    const cards = await within(latest).findAllByRole('article')
    expect(cards.map((card) => card.getAttribute('aria-label'))).toEqual(['run r8', 'run r7', 'run r6', 'run r5', 'run r4', 'run r3'])
    expect(within(cards[0]).getByRole('link', { name: 'run r8' })).toHaveAttribute('href', '/runs/r8')
    const terms = within(cards[0]).getAllByRole('term').map((term) => term.textContent)
    expect(terms).toEqual(['Net P&L', 'Win rate', 'Profit factor', 'Maximum drawdown', 'Sharpe', 'Trades', 'Expectancy', 'Charges'])
    expect(within(cards[0]).getAllByRole('definition')[0]).toHaveTextContent('₹349.00')
    expect(await within(cards[0]).findByRole('img', { name: 'Equity of run r8' })).toBeInTheDocument()
  })

  it('shows only what is newly shared since the last visit to the shared list', async () => {
    renderHome({ [SHARED_PATH]: json(page([shared('x1')])) })
    const card = await screen.findByRole('region', { name: 'Shared with you' })
    expect(await within(card).findByRole('link', { name: 'shared x1' })).toHaveAttribute('href', '/runs/x1')
    expect(card).toHaveTextContent('from bea')
    localStorage.setItem('ssp-shared-seen', String(CLOSE_1540))
    cleanup()
    renderHome({ [SHARED_PATH]: json(page([shared('x1')])) })
    expect(await screen.findByText('Nothing new is shared with you')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Everything shared' })).toHaveAttribute('href', '/shared')
  })

  it('shows the strategies edited most recently first, and only the five latest', async () => {
    const strategies = [1, 7, 3, 6, 2, 5, 4].map((updated) => strategy(`s${updated}`, updated))
    renderHome({ [STRATEGIES_PATH]: json(page(strategies)) })
    const list = await screen.findByRole('list', { name: 'Edited most recently' })
    const names = within(list).getAllByRole('link').map((link) => link.textContent)
    expect(names).toEqual(['strategy s7', 'strategy s6', 'strategy s5', 'strategy s4', 'strategy s3'])
    expect(within(list).getByRole('link', { name: 'strategy s7' })).toHaveAttribute('href', '/strategies/s7')
  })

  it('opens run setup from the new run button, and the builder from the new strategy button', async () => {
    const { router } = renderHome()
    expect(await screen.findByRole('link', { name: 'New strategy' })).toHaveAttribute('href', '/strategies/new')
    await userEvent.click(screen.getByRole('button', { name: 'New run' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/new'))
  })

  it('says which list could not be read and keeps the others', async () => {
    renderHome({
      [RUNS_PATH]: json({ error: { code: 'internal', message: 'the runs could not be read' } }, 500),
      [SHARED_PATH]: json(page([shared('x1')])),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the runs could not be read')
    expect(await screen.findByRole('link', { name: 'shared x1' })).toBeInTheDocument()
  })
})
