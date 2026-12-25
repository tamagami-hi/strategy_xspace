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
  kind: null,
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
  kind: 'split',
  confirmed_by: { username: 'admin' },
  confirmed_ts: 1,
}

const DEMERGER = {
  ...PROPOSED,
  id: 9,
  symbol: 'VEDL',
  first_day: '2026-04-30',
  new_shares: 13_317,
  old_shares: 5_000,
  kind: 'split',
  event: 'demerger',
  note: '',
  entered_by: { username: 'admin' },
}

const NO_RISE = { 'GET /api/v1/admin/lot-rises': json({ looked: true, items: [] }) }

function served(items: unknown[], routes = {}) {
  return serve({ 'GET /api/v1/auth/me': me(), [`GET ${SPLITS}`]: json({ items }), ...NO_RISE, ...routes })
}

async function rowOf(symbol: string) {
  return (await screen.findByRole('cell', { name: symbol })).closest('tr') as HTMLElement
}

describe('AdminStockSplitsPage', () => {
  it('asks the kind of a proposal to confirm it, with its note, and sends what was seen', async () => {
    const sent = served([PROPOSED, CONFIRMED], { [`POST ${SPLITS}/7/confirm`]: json(CONFIRMED) })
    renderWithClient(<AdminStockSplitsPage />)
    const row = within(await rowOf('TECHM'))
    expect(row.getByText('2-for-1 split or bonus')).toBeInTheDocument()
    expect(row.getByText('Proposed from the lots, not confirmed')).toBeInTheDocument()
    expect(row.getByText('No price step was checked.')).toBeInTheDocument()
    expect(row.getByRole('button', { name: 'Confirm TECHM 2026-11-30 as a split' })).toBeInTheDocument()
    await userEvent.click(row.getByRole('button', { name: 'Confirm TECHM 2026-11-30 as a bonus' }))
    expect(changes(sent)).toEqual([])
    await confirmChange(
      'Confirm the 1:1 bonus of TECHM, first day 2026-11-30. From then on a run of its futures or options puts its older share prices on minute candles back as they traded, and leaves out the contract month it falls in. Its note: No price step was checked.',
    )
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: `${SPLITS}/7/confirm`,
      csrf: 'the-csrf',
      body: { first_day: '2026-11-30', new_shares: 2, old_shares: 1, kind: 'bonus' },
    })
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
    expect(await screen.findByRole('button', { name: 'Enter this row' })).toBeInTheDocument()
  })

  it('says what the page holds, and names the row being changed by what it is', async () => {
    served([PROPOSED, DEMERGER])
    renderWithClient(<AdminStockSplitsPage />)
    expect(screen.getByRole('region', { name: 'Splits, bonuses and rights' })).toHaveTextContent(
      "Each stock's splits, bonuses, rights issues and demergers, each with its first day at the new price. Only a confirmed row changes a run.",
    )
    await userEvent.click(within(await rowOf('VEDL')).getByRole('button', { name: 'Edit VEDL 2026-04-30' }))
    expect(screen.getByRole('form', { name: 'Change the demerger of VEDL on 2026-04-30' })).toBeInTheDocument()
    await userEvent.click(within(await rowOf('TECHM')).getByRole('button', { name: 'Edit TECHM 2026-11-30' }))
    expect(screen.getByRole('form', { name: 'Change the split or bonus of TECHM on 2026-11-30' })).toBeInTheDocument()
  })

  it('reads the rows again when one changed before it was confirmed', async () => {
    const stale = () => Response.json({ error: { code: 'conflict', message: 'the split was changed meanwhile' } }, { status: 409 })
    const sent = served([PROPOSED], { [`POST ${SPLITS}/7/confirm`]: stale })
    renderWithClient(<AdminStockSplitsPage />)
    await userEvent.click(await screen.findByRole('button', { name: 'Confirm TECHM 2026-11-30 as a split' }))
    const reads = () => sent.filter((each) => each.method === 'GET' && each.path === SPLITS).length
    const before = reads()
    await confirmChange('Confirm the 2-for-1 split of TECHM')
    expect(await screen.findByRole('alert')).toHaveTextContent('the split was changed meanwhile')
    await waitFor(() => expect(reads()).toBe(before + 1))
  })

  it('says a confirm is working, and takes no other change until it ends', async () => {
    let answer: (response: Response) => void = () => undefined
    const slow = () => new Promise<Response>((done) => (answer = done))
    const sent = served([PROPOSED, CONFIRMED], { [`POST ${SPLITS}/7/confirm`]: slow })
    renderWithClient(<AdminStockSplitsPage />)
    const row = within(await rowOf('TECHM'))
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
    await userEvent.click(row.getByRole('button', { name: 'Confirm TECHM 2026-11-30 as a bonus' }))
    await confirmChange('Confirm the 1:1 bonus of TECHM')
    expect(await row.findByText('Working…')).toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent(
      'Confirming the 1:1 bonus of TECHM, first day 2026-11-30. This can take half a minute.',
    )
    expect(within(await rowOf('BOSCHLTD')).getByText('Confirmed by admin')).toBeInTheDocument()
    for (const button of screen.getAllByRole('button')) {
      expect(button).toBeDisabled()
    }
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    answer(Response.json(CONFIRMED))
    await waitFor(() => expect(screen.getByRole('status')).toBeEmptyDOMElement())
    expect(row.getByText('Proposed from the lots, not confirmed')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Enter this row' })).toBeEnabled()
  })

  it('names a removal and an entry while they work', async () => {
    const never = () => new Promise<Response>(() => undefined)
    served([CONFIRMED], { [`DELETE ${SPLITS}/8`]: never })
    renderWithClient(<AdminStockSplitsPage />)
    await userEvent.click(within(await rowOf('BOSCHLTD')).getByRole('button'))
    await confirmChange('Remove the 20-for-1 split of BOSCHLTD')
    expect(await screen.findByText('Working…')).toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent('Removing the 20-for-1 split of BOSCHLTD, first day 2026-12-23.')
  })

  it('says it is reading until the rows are there', () => {
    serve({ 'GET /api/v1/auth/me': me(), [`GET ${SPLITS}`]: () => new Promise<Response>(() => undefined) })
    renderWithClient(<AdminStockSplitsPage />)
    expect(screen.getByText('Reading the splits…')).toBeInTheDocument()
    expect(screen.queryByText(/No split or bonus is entered/)).not.toBeInTheDocument()
  })

  it('enters a demerger by its factor, asking no shares', async () => {
    const sent = served([], { [`POST ${SPLITS}`]: json(DEMERGER, 201) })
    renderWithClient(<AdminStockSplitsPage />)
    await userEvent.type(await screen.findByLabelText('Stock'), 'VEDL')
    fireEvent.change(screen.getByLabelText('First day at the new price'), { target: { value: '2026-04-30' } })
    expect(screen.queryByLabelText('Factor')).not.toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Kind'), 'demerger')
    expect(screen.queryByLabelText('New shares')).not.toBeInTheDocument()
    expect(screen.queryByLabelText('For old shares')).not.toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Factor'), '2.6634')
    expect(screen.getByText('The price as traded over the held one, from 1.02.')).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Source'), 'NSE')
    await userEvent.type(screen.getByLabelText('Note'), '757.25 over 284.31')
    await userEvent.click(screen.getByRole('button', { name: 'Enter this row' }))
    await confirmChange('Enter the × 2.6634 demerger of VEDL, first day 2026-04-30. It changes no run until it is confirmed.')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    const entered = { symbol: 'VEDL', first_day: '2026-04-30', event: 'demerger', factor: '2.6634' }
    expect(changes(sent)[0]?.body).toEqual({ ...entered, source: 'NSE', note: '757.25 over 284.31' })
  })

  it('confirms a demerger as one, and fills the form with its factor to edit', async () => {
    const sent = served([DEMERGER], { [`POST ${SPLITS}/9/confirm`]: json(DEMERGER) })
    renderWithClient(<AdminStockSplitsPage />)
    const row = within(await rowOf('VEDL'))
    expect(row.getByText('× 2.6634 demerger')).toBeInTheDocument()
    await userEvent.click(row.getByRole('button', { name: 'Edit VEDL 2026-04-30' }))
    expect(screen.getByLabelText('Kind')).toHaveValue('demerger')
    expect(screen.getByLabelText('Factor')).toHaveValue('2.6634')
    expect(row.queryByRole('button', { name: /as a split|as a bonus/ })).not.toBeInTheDocument()
    await userEvent.click(row.getByRole('button', { name: 'Confirm VEDL 2026-04-30 as a demerger' }))
    await confirmChange('Confirm the × 2.6634 demerger of VEDL, first day 2026-04-30.')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    const seen = { first_day: '2026-04-30', new_shares: 13_317, old_shares: 5_000, kind: 'split', event: 'demerger' }
    expect(changes(sent)[0]?.body).toEqual(seen)
  })

  it('says there is none, and enters one by hand', async () => {
    const sent = served([], { [`POST ${SPLITS}`]: json(PROPOSED, 201) })
    renderWithClient(<AdminStockSplitsPage />)
    expect(await screen.findByText(/No split or bonus is entered/)).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Stock'), 'TECHM')
    fireEvent.change(screen.getByLabelText('First day at the new price'), { target: { value: '2026-11-30' } })
    await userEvent.type(screen.getByLabelText('New shares'), '2')
    await userEvent.type(screen.getByLabelText('For old shares'), '1')
    expect(screen.getByLabelText('Kind')).toHaveValue('')
    expect(screen.getByLabelText('Kind')).toBeRequired()
    await userEvent.selectOptions(screen.getByLabelText('Kind'), 'split')
    await userEvent.type(screen.getByLabelText('Source'), 'NSE circular')
    await userEvent.click(screen.getByRole('button', { name: 'Enter this row' }))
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
