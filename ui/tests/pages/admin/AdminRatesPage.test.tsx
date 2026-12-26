import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { RateStale } from '../../../src/api/types'
import { AdminRatesPage } from '../../../src/pages/admin/AdminRatesPage'
import { RateReminder, reminderText } from '../../../src/pages/admin/RateReminder'
import { renderAt } from '../../support/routed'
import { check, importState } from './rateFixture'
import { changes, confirmChange, held, json, me, renderWithClient, serve } from './serve'
const RATES = '/api/v1/admin/risk-free-rates'
const IMPORT = '/api/v1/admin/rates/import'
const IMPORT_STATE = importState({ configured: false, last: null, check: check({ answer: 'not_checked', week: null }) })
const row = (id: number, from: string, pct: string, note: string | null) => ({
  id,
  effective_from: from,
  rate_pct: pct,
  rate_ppb: 0,
  source: 'admin',
  entered_by: { id: 'u1', username: 'admin' },
  entered_ts: 0,
  verified: null,
  evidence: null,
  note,
})
const DAY = 86_400_000
describe('AdminRatesPage', () => {
  it('enters a rate as typed and lists the rows with who entered them', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${RATES}`]: json({ items: [row(7, '2026-10-01', '5.25', 'policy'), row(3, '2026-06-06', '5.50', null)] }),
      [`POST ${RATES}`]: json(row(8, '2026-10-30', '5.50', null), 201),
    })
    renderWithClient(<AdminRatesPage />)
    expect(await screen.findByText('5.25%')).toBeInTheDocument()
    expect(screen.getByText('policy')).toBeInTheDocument()
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-10-30' } })
    await userEvent.type(screen.getByLabelText('Rate, %'), '5.50')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the rate' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Enter the repo rate 5.50% from 2026-10-30')
    await screen.findByText('5.25%')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)).toEqual([
      { method: 'POST', path: RATES, csrf: 'the-csrf', body: { effective_from: '2026-10-30', rate_pct: '5.50', note: null } },
    ])
  })
  it('says no rate is entered in place of an empty table', async () => {
    serve({ 'GET /api/v1/auth/me': me(), [`GET ${RATES}`]: json({ items: [] }) })
    renderWithClient(<AdminRatesPage />)
    expect(await screen.findByText('No rate is entered')).toBeInTheDocument()
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
    expect(screen.queryByRole('form', { name: 'Correct a rate' })).not.toBeInTheDocument()
  })
  it('draws its figures, forms and table only once both reads have answered, so nothing on it moves', async () => {
    const imported = held()
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${RATES}`]: json({ items: [row(7, '2026-10-01', '5.25', null)] }),
      [`GET ${IMPORT}`]: imported.route,
    })
    renderWithClient(<AdminRatesPage />)
    await waitFor(() => expect(sent.map((each) => each.path)).toEqual(expect.arrayContaining([RATES, IMPORT])))
    await new Promise((settle) => setTimeout(settle, 0))
    expect(screen.queryByRole('region', { name: "RBI's figures" })).not.toBeInTheDocument()
    expect(screen.queryByRole('form', { name: 'Enter a rate' })).not.toBeInTheDocument()
    expect(screen.queryByRole('form', { name: 'Correct a rate' })).not.toBeInTheDocument()
    expect(screen.queryByText('5.25%')).not.toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'The rate in force' })).not.toBeInTheDocument()
    imported.answer(IMPORT_STATE)
    expect(await screen.findByRole('region', { name: "RBI's figures" })).toBeInTheDocument()
    expect(screen.getByRole('form', { name: 'Enter a rate' })).toBeInTheDocument()
    expect(screen.getByRole('form', { name: 'Correct a rate' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Correct the rate' })).toBeEnabled()
    expect(screen.getByText('5.25%')).toBeInTheDocument()
  })
  it('corrects a row with its reason', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${RATES}`]: json({ items: [row(7, '2026-10-01', '5.25', null)] }),
      [`PATCH ${RATES}/7`]: json(row(7, '2026-10-01', '5.20', 'typo')),
    })
    renderWithClient(<AdminRatesPage />)
    await userEvent.type(await screen.findByLabelText('Corrected rate, %'), '5.20')
    await userEvent.type(screen.getByLabelText('Why'), 'typo')
    await userEvent.click(screen.getByRole('button', { name: 'Correct the rate' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Correct the rate from 2026-10-01 to 5.20%: typo')
    await screen.findByText('5.25%')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)).toEqual([
      { method: 'PATCH', path: `${RATES}/7`, csrf: 'the-csrf', body: { rate_pct: '5.20', note: 'typo' } },
    ])
  })
})
describe('RateReminder', () => {
  const stale = (overrides: Partial<RateStale> = {}): RateStale => ({
    kind: 'risk_free_rate_stale',
    last_entered_ts: 0,
    last_fetched_ts: null,
    in_force: { id: 7, effective_from: '2026-12-04', rate_ppb: 60_000_000 },
    ...overrides,
  })
  it('says what to do and names the rate in force, never that one is missing', () => {
    expect(reminderText(stale({ last_fetched_ts: 2 * DAY }), 11 * DAY)).toBe(
      "Fetch RBI's figures again to check the repo rate: 6.00% is in force since 2026-12-04, and RBI's figures were last fetched 9 days ago",
    )
    expect(reminderText(stale(), 9 * DAY)).toBe(
      "Check RBI's repo rate and enter it again, changed or not: 6.00% is in force since 2026-12-04, last entered 9 days ago",
    )
  })
  it("says the same of a rate only the import entered", () => {
    expect(reminderText(stale({ last_entered_ts: null, last_fetched_ts: 0 }), 9 * DAY)).toMatch(/^Fetch RBI's figures again .*6\.00% is in force/)
  })
  it('reminds the admin on the page, with the way to the repo rate', async () => {
    renderAt('/', { 'GET /api/v1/auth/me': me([stale({ last_entered_ts: Date.now() - 9 * DAY - 5 })]) })
    const told = await screen.findByRole('status')
    expect(told).toHaveTextContent("Check RBI's repo rate and enter it again, changed or not: 6.00% is in force since 2026-12-04, last entered 9 days ago")
    expect(within(told).getByRole('link', { name: 'Open the repo rate' })).toHaveAttribute('href', '/admin/rates')
  })
  it('asks for a rate when none is in force and says nothing when none is due', () => {
    expect(reminderText(stale({ last_entered_ts: null, in_force: null }), 0)).toBe('Enter the repo rate: none is in force yet')
    expect(reminderText(stale({ last_entered_ts: null, in_force: null, last_fetched_ts: 0 }), 9 * DAY)).toBe(
      "Enter the repo rate: none is in force yet; RBI's figures were last fetched 9 days ago",
    )
    serve({ 'GET /api/v1/auth/me': me() })
    renderWithClient(<RateReminder />)
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
  })
})
