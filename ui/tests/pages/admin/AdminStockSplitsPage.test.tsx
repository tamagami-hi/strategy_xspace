import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { AdminStockSplitsPage } from '../../../src/pages/admin/AdminStockSplitsPage'
import { changes, confirmChange, json, me, renderWithClient, serve } from './serve'

const SPLITS = '/api/v1/admin/stock-splits'
const PROPOSED = {
  id: 7,
  symbol: 'TECHM',
  first_day: '2026-11-30',
  new_shares: 2,
  old_shares: 1,
  kind: 'split',
  source: 'nse NSE_FO_contract_27112026.csv.gz 2026-11-27',
  note: 'No price step was checked.',
  entered_by: null,
  entered_ts: 0,
  confirmed_by: null,
  confirmed_ts: null,
}
const CONFIRMED = {
  ...PROPOSED,
  id: 8,
  symbol: 'BOSCHLTD',
  first_day: '2026-12-23',
  new_shares: 20,
  confirmed_by: { username: 'admin' },
  confirmed_ts: 1,
}

function served(items: unknown[], routes = {}) {
  return serve({ 'GET /api/v1/auth/me': me(), [`GET ${SPLITS}`]: json({ items }), ...routes })
}

async function rowOf(symbol: string) {
  return (await screen.findByRole('cell', { name: symbol })).closest('tr') as HTMLElement
}

describe('AdminStockSplitsPage', () => {
  it('says what a proposal changes, shows who proposed it, and confirms it by its id', async () => {
    const sent = served([PROPOSED, CONFIRMED], { [`POST ${SPLITS}/7/confirm`]: json(CONFIRMED) })
    renderWithClient(<AdminStockSplitsPage />)
    const row = within(await rowOf('TECHM'))
    expect(row.getByText('2-for-1 split')).toBeInTheDocument()
    expect(row.getByText('Proposed from the lots, not confirmed')).toBeInTheDocument()
    expect(row.getByText('No price step was checked.')).toBeInTheDocument()
    await userEvent.click(row.getByRole('button', { name: 'Confirm TECHM 2026-11-30' }))
    expect(changes(sent)).toEqual([])
    await confirmChange(
      'Confirm the 2-for-1 split of TECHM, first day 2026-11-30. From then on a run of its futures or options leaves out every day before it.',
    )
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toMatchObject({ method: 'POST', path: `${SPLITS}/7/confirm`, csrf: 'the-csrf' })
  })

  it('offers no edit of a confirmed row, only its removal', async () => {
    const sent = served([CONFIRMED], { [`DELETE ${SPLITS}/8`]: () => new Response(null, { status: 204 }) })
    renderWithClient(<AdminStockSplitsPage />)
    const row = within(await rowOf('BOSCHLTD'))
    expect(row.getByText('Confirmed by admin')).toBeInTheDocument()
    expect(row.getAllByRole('button').map((button) => button.textContent)).toEqual(['Remove BOSCHLTD 2026-12-23'])
    await userEvent.click(row.getByRole('button'))
    await confirmChange('Remove the 20-for-1 split of BOSCHLTD, first day 2026-12-23. It will not be proposed again.')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toMatchObject({ method: 'DELETE', path: `${SPLITS}/8` })
  })

  it('fills the form with a proposal to edit, and saves it as a bonus', async () => {
    const sent = served([PROPOSED], { [`PATCH ${SPLITS}/7`]: json(PROPOSED) })
    renderWithClient(<AdminStockSplitsPage />)
    await userEvent.click(within(await rowOf('TECHM')).getByRole('button', { name: 'Edit TECHM 2026-11-30' }))
    expect(screen.getByLabelText('Stock')).toHaveValue('TECHM')
    expect(screen.getByLabelText('New shares')).toHaveValue(2)
    await userEvent.selectOptions(screen.getByLabelText('Kind'), 'bonus')
    await userEvent.click(screen.getByRole('button', { name: 'Save the change' }))
    await confirmChange('Change it to a 1:1 bonus of TECHM, first day 2026-11-30.')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    const { id, entered_by, entered_ts, confirmed_by, confirmed_ts, ...fields } = PROPOSED
    expect([id, entered_by, entered_ts, confirmed_by, confirmed_ts]).toEqual([7, null, 0, null, null])
    expect(changes(sent)[0]).toMatchObject({ method: 'PATCH', path: `${SPLITS}/7`, body: { ...fields, kind: 'bonus' } })
    expect(await screen.findByRole('button', { name: 'Enter the split' })).toBeInTheDocument()
  })

  it('says there is none, and enters one by hand', async () => {
    const sent = served([], { [`POST ${SPLITS}`]: json(PROPOSED, 201) })
    renderWithClient(<AdminStockSplitsPage />)
    expect(await screen.findByText(/No split or bonus is entered/)).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Stock'), 'TECHM')
    fireEvent.change(screen.getByLabelText('First day at the new price'), { target: { value: '2026-11-30' } })
    await userEvent.type(screen.getByLabelText('New shares'), '2')
    await userEvent.type(screen.getByLabelText('For old shares'), '1')
    await userEvent.type(screen.getByLabelText('Source'), 'NSE circular')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the split' }))
    await confirmChange('Enter the 2-for-1 split of TECHM, first day 2026-11-30. It changes no run until it is confirmed.')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]?.body).toEqual({
      symbol: 'TECHM',
      first_day: '2026-11-30',
      new_shares: 2,
      old_shares: 1,
      kind: 'split',
      source: 'NSE circular',
      note: '',
    })
  })
})
