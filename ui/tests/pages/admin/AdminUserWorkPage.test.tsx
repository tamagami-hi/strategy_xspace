import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { adminNote } from '../../../src/pages/shell/readOnly'
import { runRoutes } from '../../results/serveRun'
import { renderAt } from '../../support/routed'
import { json, me } from './serve'

vi.mock('lightweight-charts', async () => (await import('../../results/plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../../results/plotting')).fakeFigure())

const ACCOUNTS = 'GET /api/v1/admin/users?limit=500'
const STRATEGIES = 'GET /api/v1/strategies?owner_id=u2&archived=true&limit=100'
const RUNS = 'GET /api/v1/runs?owner_id=u2&limit=100'
const page = (items: unknown[], next: string | null = null, total = items.length) =>
  json({ items, next_cursor: next, total })
const ann = {
  id: 'u2',
  username: 'ann',
  role: 'user',
  active: true,
  must_change_password: false,
  storage_quota_bytes: null,
  created_ts: 0,
  last_login_ts: null,
}
const strategy = (fields: object = {}) => ({
  id: 's1',
  name: 'Short straddle',
  latest_version: 3,
  archived: false,
  updated_ts: 1_793_449_800_000,
  runs: 4,
  copied_from: null,
  ...fields,
})
const run = {
  id: 'r1',
  name: 'October',
  strategy: { id: 's1', name: 'Short straddle', version: 3 },
  date_from: '2026-10-01',
  date_to: '2026-10-30',
  status: 'done',
  days_done: 22,
  days_total: 22,
  metrics: null,
}

describe('AdminUserWorkPage', () => {
  it('heads the page People, with the way back to every user', async () => {
    renderAt('/admin/users/u2', { [ACCOUNTS]: page([ann]), [STRATEGIES]: page([]), [RUNS]: page([]) })
    expect(await screen.findByRole('heading', { level: 1, name: 'People' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'All users' })).toHaveAttribute('href', '/admin/users')
  })

  it("lists the user's strategies and runs through the user routes, each opening read-only", async () => {
    renderAt('/admin/users/u2', {
      [ACCOUNTS]: page([ann]),
      [STRATEGIES]: page([strategy()]),
      [RUNS]: page([run]),
    })
    expect(await screen.findByRole('heading', { name: 'The work of ann' })).toBeInTheDocument()
    expect(screen.getByText(/read-only/)).toBeInTheDocument()
    expect(screen.getByText(/recorded in the audit log/)).toBeInTheDocument()
    const opened = await screen.findByRole('link', { name: 'Short straddle' })
    expect(opened).toHaveAttribute('href', '/strategies/s1')
    const row = opened.closest('tr') as HTMLElement
    expect(within(row).getByText('3')).toBeInTheDocument()
    expect(within(row).getByText('4')).toBeInTheDocument()
    expect(within(row).getByText('2026-10-31 18:00')).toBeInTheDocument()
    const result = screen.getByRole('link', { name: 'October' })
    expect(result).toHaveAttribute('href', '/runs/r1')
    const line = result.closest('tr') as HTMLElement
    expect(within(line).getByText('Short straddle, version 3')).toBeInTheDocument()
    expect(within(line).getByText('2026-10-01 to 2026-10-30')).toBeInTheDocument()
    expect(within(line).getByText('done')).toBeInTheDocument()
    expect(within(line).getByText('22 of 22 days')).toBeInTheDocument()
  })

  it('says one day, one strategy and one run in the singular', async () => {
    renderAt('/admin/users/u2', {
      [ACCOUNTS]: page([ann]),
      [STRATEGIES]: page([strategy()]),
      [RUNS]: page([{ ...run, days_done: 1, days_total: 1 }]),
    })
    expect(await screen.findByText('1 of 1 day')).toBeInTheDocument()
    expect(screen.getByText('1 of 1 strategy')).toBeInTheDocument()
    expect(screen.getByText('1 of 1 run')).toBeInTheDocument()
  })

  it('marks an archived strategy and a copy', async () => {
    renderAt('/admin/users/u2', {
      [ACCOUNTS]: page([ann]),
      [STRATEGIES]: page([
        strategy({
          archived: true,
          copied_from: { strategy_id: 's0', version: 1, owner_username: 'bob' },
        }),
      ]),
      [RUNS]: page([]),
    })
    const row = (await screen.findByRole('link', { name: 'Short straddle' })).closest('tr') as HTMLElement
    expect(within(row).getByText('archived, a copy from bob')).toBeInTheDocument()
  })

  it('names the owner on the run the admin opens from here, read-only', async () => {
    renderAt('/admin/users/u2', {
      ...runRoutes({
        'GET /api/v1/auth/me': me(),
        'GET /api/v1/runs/r1/shares': json({ error: { code: 'not_found', message: 'no' } }, 404),
      }),
      [ACCOUNTS]: page([ann]),
      [STRATEGIES]: page([strategy()]),
      [RUNS]: page([run]),
    })
    await userEvent.click(await screen.findByRole('link', { name: 'October' }))
    expect(await screen.findByText("Opened as the admin, read-only: this is ann's run")).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Adjust' })).not.toBeInTheDocument()
  })

  it("says whose strategy the admin reads, or another user's when the way in did not say", () => {
    expect(adminNote('ann', 'strategy')).toBe("Opened as the admin, read-only: this is ann's strategy")
    expect(adminNote(undefined, 'run')).toBe("Opened as the admin, read-only: this is another user's run")
  })

  it('says when the user has no work', async () => {
    renderAt('/admin/users/u2', { [ACCOUNTS]: page([ann]), [STRATEGIES]: page([]), [RUNS]: page([]) })
    expect(await screen.findByText('No strategy is saved')).toBeInTheDocument()
    expect(await screen.findByText('No run is started')).toBeInTheDocument()
  })

  it('reads further pages of runs', async () => {
    renderAt('/admin/users/u2', {
      [ACCOUNTS]: page([ann]),
      [STRATEGIES]: page([]),
      [RUNS]: page([run], 'more', 2),
      [`${RUNS}&cursor=more`]: page([{ ...run, id: 'r2', name: 'September' }], null, 2),
    })
    expect(await screen.findByText('1 of 2 runs')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Show more' }))
    expect(await screen.findByRole('link', { name: 'September' })).toBeInTheDocument()
  })

  it('says when no such user exists', async () => {
    renderAt('/admin/users/u9', { [ACCOUNTS]: page([ann]) })
    expect(await screen.findByText('No such user')).toBeInTheDocument()
  })
})
