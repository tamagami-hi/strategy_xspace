import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { LockedHoldout } from '../../../src/api/types'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt, signedIn } from '../../support/routed'
import { json } from '../admin/serve'
import { PARAMETERS } from '../sweeps/fixtures'
import { RANGE, SETUP, strategyRoutes } from './setupFixtures'

const SWEEP = '/sweeps/new?strategy=s1&version=1'
const PAGES = [SETUP, SWEEP]
const OWN: LockedHoldout = { strategy_id: 's1', strategy_name: 'straddle', from_date: '2026-10-27', to_date: '2026-10-28' }
const COPY: LockedHoldout = { strategy_id: 's2', strategy_name: 'straddle (copy)', from_date: '2026-10-22', to_date: '2026-10-23' }
const OWN_NOTE =
  "These dates touch this strategy's locked hold-out, 2026-10-27 to 2026-10-28. Choose dates clear of it, or spend it first."
const COPY_NOTE =
  'These dates touch the locked hold-out of your strategy “straddle (copy)”, 2026-10-22 to 2026-10-23, in the same family of copies. Choose dates clear of it, or spend it first.'

async function setUp(path: string, locks: LockedHoldout[] | null | undefined, routes = {}) {
  const rendered = renderAt(path, {
    ...strategyRoutes({ parameters: PARAMETERS }),
    'GET /api/v1/strategies/s1': json({ id: 's1', name: 'straddle', latest_version: 1, versions: [], locked_holdouts: locks }),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    'GET /api/v1/market/underlyings?from=2026-10-19&to=2026-10-26': json(CATALOGUE),
    'GET /api/v1/market/underlyings?from=2026-10-19&to=2026-10-21': json(CATALOGUE),
    'GET /api/v1/sweeps?strategy_id=s1&limit=1': json({ items: [], next_cursor: null, total: 0 }),
    ...routes,
  })
  const range = within(await screen.findByRole('group', { name: 'The range' }))
  await waitFor(() => expect(range.getByLabelText('To')).toHaveValue('2026-10-28'))
  return { ...rendered, range }
}

const until = (date: string) => fireEvent.change(screen.getByLabelText('To'), { target: { value: date } })
const start = () => screen.getByRole('button', { name: 'Start' })
const told = () => screen.getByRole('list', { name: 'Why the range cannot be backtested' })

describe('a locked hold-out under the chosen dates (UI-27)', () => {
  it.each(PAGES)('is named beside the dates and keeps Start off until they are clear of it, at %s', async (path) => {
    const { range } = await setUp(path, [OWN, COPY])
    expect(range.getByText(OWN_NOTE)).toBeInTheDocument()
    expect(range.getByText(COPY_NOTE)).toBeInTheDocument()
    expect(within(told()).getAllByRole('listitem').map((each) => each.textContent)).toEqual([OWN_NOTE, COPY_NOTE])
    expect(start()).toBeDisabled()
    until('2026-10-26')
    expect(range.queryByText(OWN_NOTE)).not.toBeInTheDocument()
    expect(range.getByText(COPY_NOTE)).toBeInTheDocument()
    until('2026-10-21')
    await waitFor(() => expect(screen.queryByText(/locked hold-out/)).not.toBeInTheDocument())
  })

  it('lets a run start once the dates are clear', async () => {
    await setUp(SETUP, [OWN])
    expect(start()).toBeDisabled()
    expect(screen.getByRole('button', { name: 'The range, has a problem' })).toBeInTheDocument()
    until('2026-10-26')
    await waitFor(() => expect(start()).toBeEnabled())
    expect(screen.getByRole('button', { name: 'The range, done' })).toBeInTheDocument()
  })

  it('is said once for a walk-forward too, beside its windows', async () => {
    const { range } = await setUp(SWEEP, [COPY])
    await userEvent.click(screen.getByRole('checkbox', { name: 'Walk-forward' }))
    expect(range.getAllByText(COPY_NOTE)).toHaveLength(1)
    expect(start()).toBeDisabled()
  })

  it.each([
    ['holds none', []],
    ['is not told', null],
    ['is a release that says nothing of it', undefined],
  ])('is not made up when the answer %s', async (_, locks) => {
    await setUp(SETUP, locks)
    await waitFor(() => expect(start()).toBeEnabled())
    expect(screen.queryByText(/hold-out/)).not.toBeInTheDocument()
  })
})

describe('a strategy read before a lock', () => {
  it('is read again once a hold-out is locked, so its setups and those of its family know of it', async () => {
    const detail = { id: 's1', name: 'straddle', description: null, latest_version: 1, archived: false, created_ts: 0, updated_ts: 0, copied_from: null }
    const { sent } = renderAt('/strategies/s1', {
      ...strategyRoutes(),
      'GET /api/v1/auth/me': signedIn('user'),
      'GET /api/v1/strategies/s1': json({ ...detail, versions: [{ version: 1, created_ts: 0 }], locked_holdouts: [] }),
      'GET /api/v1/strategies/s1/holdout': json({ error: { code: 'not_found', message: 'not found' } }, 404),
      'POST /api/v1/strategies/s1/holdout': json({ holdout_id: 'h1', from_date: '2026-10-27', to_date: '2026-10-28', locked_ts: 0, spent_ts: null, spent_run_id: null }, 201),
    })
    const reads = () => sent.filter((each) => each.method === 'GET' && each.path === '/api/v1/strategies/s1').length
    await userEvent.click(await screen.findByRole('tab', { name: 'Hold-out' }))
    fireEvent.change(await screen.findByLabelText('Hold-out from'), { target: { value: '2026-10-27' } })
    fireEvent.change(screen.getByLabelText('Hold-out to'), { target: { value: '2026-10-28' } })
    const before = reads()
    await userEvent.click(screen.getByRole('button', { name: 'Lock a hold-out' }))
    await userEvent.click(screen.getByRole('button', { name: 'Yes, lock it' }))
    await waitFor(() => expect(reads()).toBe(before + 1))
  })
})
