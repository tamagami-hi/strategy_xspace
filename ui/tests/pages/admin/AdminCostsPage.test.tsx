import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import {
  AdminChargesPage,
  AdminFreezesPage,
  AdminLotsPage,
  AdminPlansPage,
  AdminSessionsPage,
} from '../../../src/pages/admin/AdminCostsPage'
import { type Route, changes, confirmChange, json, me, renderWithClient, serve } from './serve'

const LOTS = '/api/v1/admin/lot-sizes'
const CHARGES = '/api/v1/admin/charges'
const SESSIONS = '/api/v1/admin/sessions'
const PLANS = '/api/v1/admin/brokerage-plans'
const FREEZES = '/api/v1/admin/freeze-quantities'
const plan = (id: number, name: string, verified: boolean) => ({
  id,
  name,
  instrument_kind: 'index_option',
  per_order_paise: 2000,
  pct: '0.03',
  pct_ppb: 300_000,
  cap_paise: null,
  effective_from: '2026-01-01',
  source: 'entered by admin',
  verified,
  verified_ts: null,
  note: '',
})
const lot = (id: number, underlying: string, verified: boolean) => ({
  id,
  underlying,
  instrument_kind: 'index_option',
  lot_size: 65,
  first_expiry: '2026-01-27',
  source: 'seed',
  verified,
  verified_ts: verified ? 1_793_449_800_000 : null,
  note: 'from the circular',
})
const charge = {
  id: 2,
  exchange: 'NSE',
  instrument_kind: 'index_option',
  component: 'stt',
  side: 'sell',
  basis: 'premium_turnover',
  rate_ppb: 15_000_000,
  rate_pct: '0.15',
  applies_to: null,
  effective_from: '2026-04-01',
  source: 'seed',
  verified: false,
  verified_ts: null,
  note: '',
}
const session = {
  id: 3,
  exchange: 'BSE',
  segment: 'fo',
  open: '09:15:00',
  close: '15:30:00',
  expiring_index_close: null,
  effective_from: '2026-01-01',
  source: 'seed',
  verified: false,
  verified_ts: null,
  note: '',
}

function tables(routes: Record<string, Route>) {
  return serve({
    'GET /api/v1/auth/me': me(),
    [`GET ${LOTS}`]: json({ items: [] }),
    [`GET ${CHARGES}`]: json({ items: [] }),
    [`GET ${SESSIONS}`]: json({ items: [] }),
    [`GET ${PLANS}`]: json({ items: [] }),
    [`GET ${FREEZES}`]: json({ items: [] }),
    ...routes,
  })
}

const PAGES = {
  'Brokerage plans': AdminPlansPage,
  'Freeze quantities': AdminFreezesPage,
  Charges: AdminChargesPage,
  Sessions: AdminSessionsPage,
}

function open(name: keyof typeof PAGES) {
  const Page = PAGES[name]
  renderWithClient(<Page />)
}

describe('AdminCostsPage: brokerage plans', () => {
  it('says how to enter a flat fee: the percentage and the cap left blank', () => {
    tables({})
    open('Brokerage plans')
    expect(screen.getByRole('form', { name: 'Enter a brokerage plan' })).toHaveTextContent(
      'For a flat fee leave the percentage and the cap blank: an order pays the lesser of its fee and its percentage up to the cap, so a 0 in either charges nothing.',
    )
  })

  it('enters a plan with paise as numbers and the percentage as typed', async () => {
    const sent = tables({ [`POST ${PLANS}`]: json(plan(4, 'flat 20', false), 201) })
    open('Brokerage plans')
    await userEvent.type(screen.getByLabelText('Name'), 'flat 20')
    await userEvent.type(screen.getByLabelText('Per order, paise'), '2000')
    await userEvent.type(screen.getByLabelText('Percentage of turnover, %'), '0.03')
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-01-01' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enter the plan' }))
    await confirmChange('flat 20')
    await screen.findByRole('button', { name: 'Enter the plan' })
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: PLANS,
        csrf: 'the-csrf',
        body: {
          name: 'flat 20',
          instrument_kind: 'index_option',
          per_order_paise: 2000,
          pct: '0.03',
          cap_paise: null,
          effective_from: '2026-01-01',
          note: null,
        },
      },
    ])
  })

  it('verifies a plan that is not verified yet', async () => {
    const sent = tables({
      [`GET ${PLANS}`]: json({ items: [plan(4, 'flat 20', false), plan(5, 'flat 10', true)] }),
      [`POST ${PLANS}/4/verify`]: json(plan(4, 'flat 20', true)),
    })
    open('Brokerage plans')
    expect(await screen.findByText('verified')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Verify flat 20' }))
    await confirmChange('flat 20')
    await screen.findByText('flat 10')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)).toEqual([{ method: 'POST', path: `${PLANS}/4/verify`, csrf: 'the-csrf', body: {} }])
  })

  it('shows a plan in rupees, from paise, with its source', async () => {
    tables({ [`GET ${PLANS}`]: json({ items: [plan(4, 'flat 20', false)] }) })
    open('Brokerage plans')
    const row = (await screen.findByText('flat 20')).closest('tr') as HTMLElement
    expect(within(row).getByText('₹20.00')).toBeInTheDocument()
    expect(within(row).getByText('entered by admin')).toBeInTheDocument()
  })
})

describe('AdminCostsPage: freeze quantities', () => {
  const freeze = {
    id: 7,
    underlying: 'NIFTY',
    instrument_kind: 'index_option',
    freeze_qty: 1800,
    effective_from: '2026-07-01',
    source: 'entered by admin',
    verified: false,
    verified_ts: null,
    note: '',
  }

  it('lists the freeze quantities and enters one in units', async () => {
    const sent = tables({
      [`GET ${FREEZES}`]: json({ items: [freeze] }),
      [`POST ${FREEZES}`]: json({ ...freeze, id: 8, freeze_qty: 3510, effective_from: '2026-10-05' }, 201),
    })
    open('Freeze quantities')
    const row = (await screen.findByText('1,800')).closest('tr') as HTMLElement
    expect(within(row).getByText('NIFTY')).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Underlying'), 'NIFTY')
    await userEvent.type(screen.getByLabelText('Freeze quantity, units'), '3510')
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-10-05' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enter the freeze quantity' }))
    await confirmChange('NIFTY index_option, freeze 3510, from 2026-10-05')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({
      underlying: 'NIFTY',
      instrument_kind: 'index_option',
      freeze_qty: 3510,
      effective_from: '2026-10-05',
      note: null,
    })
  })
})

describe('AdminCostsPage: lot sizes', () => {
  it('lists every row with its source and whether it is verified', async () => {
    tables({ [`GET ${LOTS}`]: json({ items: [lot(1, 'NIFTY', true), lot(2, 'SENSEX', false)] }) })
    renderWithClient(<AdminLotsPage />)
    const row = (await screen.findByText('NIFTY')).closest('tr') as HTMLElement
    expect(within(row).getByText('65')).toBeInTheDocument()
    expect(within(row).getByText('2026-01-27')).toBeInTheDocument()
    expect(within(row).getByText('seed')).toBeInTheDocument()
    expect(within(row).getByText('verified 2026-10-31')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Verify SENSEX index_option from 2026-01-27' })).toBeInTheDocument()
    expect(screen.getByText('2 rows, 1 unverified')).toBeInTheDocument()
  })

  it('says one row in the singular', async () => {
    tables({ [`GET ${LOTS}`]: json({ items: [lot(1, 'NIFTY', true)] }) })
    renderWithClient(<AdminLotsPage />)
    expect(await screen.findByText('1 row, 0 unverified')).toBeInTheDocument()
  })

  it('enters a row and says nothing changed when the confirmation is cancelled', async () => {
    const sent = tables({ [`POST ${LOTS}`]: json(lot(9, 'BANKNIFTY', false), 201) })
    renderWithClient(<AdminLotsPage />)
    await userEvent.type(screen.getByLabelText('Underlying'), 'BANKNIFTY')
    await userEvent.type(screen.getByLabelText('Lot size'), '30')
    fireEvent.change(screen.getByLabelText('First expiry'), { target: { value: '2026-05-26' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enter the lot size' }))
    const dialog = await screen.findByRole('alertdialog')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    expect(changes(sent)).toEqual([])
    await userEvent.click(screen.getByRole('button', { name: 'Enter the lot size' }))
    await confirmChange('BANKNIFTY index_option, lot 30, from 2026-05-26')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: LOTS,
      csrf: 'the-csrf',
      body: {
        underlying: 'BANKNIFTY',
        instrument_kind: 'index_option',
        lot_size: 30,
        first_expiry: '2026-05-26',
        note: null,
      },
    })
    await waitFor(() => expect(screen.getByLabelText('Underlying')).toHaveValue(''))
  })

  it('shows the server refusal of an overlapping row and keeps what was typed', async () => {
    tables({
      [`POST ${LOTS}`]: json(
        { error: { code: 'conflict', message: 'a row for NIFTY index_option from 2026-01-27 exists' } },
        409,
      ),
    })
    renderWithClient(<AdminLotsPage />)
    await userEvent.type(screen.getByLabelText('Underlying'), 'NIFTY')
    await userEvent.type(screen.getByLabelText('Lot size'), '65')
    fireEvent.change(screen.getByLabelText('First expiry'), { target: { value: '2026-01-27' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enter the lot size' }))
    await confirmChange('NIFTY')
    expect(await screen.findByRole('alert')).toHaveTextContent('a row for NIFTY index_option from 2026-01-27 exists')
    expect(screen.getByLabelText('Underlying')).toHaveValue('NIFTY')
  })

  it('changes a row with every field, and warns that it stops being verified', async () => {
    const sent = tables({
      [`GET ${LOTS}`]: json({ items: [lot(1, 'NIFTY', true)] }),
      [`PATCH ${LOTS}/1`]: json(lot(1, 'NIFTY', false)),
    })
    renderWithClient(<AdminLotsPage />)
    await userEvent.click(await screen.findByRole('button', { name: 'Change NIFTY index_option from 2026-01-27' }))
    expect(screen.getByLabelText('Underlying')).toHaveValue('NIFTY')
    await userEvent.clear(screen.getByLabelText('Lot size'))
    await userEvent.type(screen.getByLabelText('Lot size'), '75')
    await userEvent.click(screen.getByRole('button', { name: 'Change the row' }))
    await confirmChange(/stops being verified/)
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'PATCH',
      path: `${LOTS}/1`,
      csrf: 'the-csrf',
      body: {
        underlying: 'NIFTY',
        instrument_kind: 'index_option',
        lot_size: 75,
        first_expiry: '2026-01-27',
        note: 'from the circular',
      },
    })
    await screen.findByRole('button', { name: 'Enter the lot size' })
  })

  it('finds rows by what they are named and verifies one', async () => {
    const sent = tables({
      [`GET ${LOTS}`]: json({ items: [lot(1, 'NIFTY', false), lot(2, 'SENSEX', false)] }),
      [`POST ${LOTS}/2/verify`]: json(lot(2, 'SENSEX', true)),
    })
    renderWithClient(<AdminLotsPage />)
    await screen.findByText('NIFTY')
    await userEvent.type(screen.getByLabelText('Find a row'), 'sensex')
    expect(screen.queryByText('NIFTY')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Verify SENSEX index_option from 2026-01-27' }))
    await confirmChange('SENSEX index_option from 2026-01-27')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({ method: 'POST', path: `${LOTS}/2/verify`, csrf: 'the-csrf', body: {} })
  })
})

describe('AdminCostsPage: charges', () => {
  it('lists a charge at its percentage', async () => {
    tables({ [`GET ${CHARGES}`]: json({ items: [charge] }) })
    open('Charges')
    const row = (await screen.findByRole('cell', { name: 'stt' })).closest('tr') as HTMLElement
    expect(within(row).getByText('0.15%')).toBeInTheDocument()
    expect(within(row).getByText('premium_turnover')).toBeInTheDocument()
  })

  it('says which component is entered for one side only, naming its rows, and that the other side pays none of it', async () => {
    const later = { ...charge, id: 4, rate_pct: '0.1', effective_from: '2026-10-01' }
    tables({ [`GET ${CHARGES}`]: json({ items: [charge, later] }) })
    open('Charges')
    expect(await screen.findByRole('note', { name: 'Charges entered for one side only' })).toHaveTextContent(
      'NSE index_option stt is entered for the sell side only (NSE index_option stt on sell from 2026-10-01, and 1 earlier row): a buy pays none of it.',
    )
  })

  it('warns of nothing when both sides have a row', async () => {
    tables({
      [`GET ${CHARGES}`]: json({
        items: [charge, { ...charge, id: 5, side: 'buy' }, { ...charge, id: 6, component: 'gst', side: 'both' }],
      }),
    })
    open('Charges')
    await screen.findAllByRole('cell', { name: 'stt' })
    expect(screen.queryByRole('note', { name: 'Charges entered for one side only' })).not.toBeInTheDocument()
  })

  it('names rows that apply to the same fills from one date, which the engine uses neither of', async () => {
    tables({
      [`GET ${CHARGES}`]: json({
        items: [charge, { ...charge, id: 7, side: 'both' }, { ...charge, id: 8, side: 'buy', effective_from: '2026-10-01' }],
      }),
    })
    open('Charges')
    expect(await screen.findByRole('note', { name: 'Charge rows in force together' })).toHaveTextContent(
      'NSE index_option stt on sell from 2026-04-01 and NSE index_option stt on both from 2026-04-01 apply to the same fills from one date: neither is used, so stt reads unknown on those fills until one is changed.',
    )
  })

  it('enters a charge with the rate as typed and what it is levied on', async () => {
    const sent = tables({ [`POST ${CHARGES}`]: json(charge, 201) })
    open('Charges')
    await userEvent.selectOptions(screen.getByLabelText('Component'), 'gst')
    await userEvent.selectOptions(screen.getByLabelText('Side'), 'both')
    await userEvent.selectOptions(screen.getByLabelText('Basis'), 'charges')
    await userEvent.type(screen.getByLabelText('Rate, %'), '18.00')
    await userEvent.click(screen.getByRole('checkbox', { name: 'brokerage' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'exchange_txn' }))
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-04-01' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enter the charge' }))
    await confirmChange('NSE index_option gst on both at 18.00% from 2026-04-01')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({
      exchange: 'NSE',
      instrument_kind: 'index_option',
      component: 'gst',
      side: 'both',
      basis: 'charges',
      rate_pct: '18.00',
      applies_to: ['exchange_txn', 'brokerage'],
      effective_from: '2026-04-01',
      note: null,
    })
  })

  it('sends no list when a charge is levied on nothing named', async () => {
    const sent = tables({
      [`GET ${CHARGES}`]: json({ items: [charge] }),
      [`PATCH ${CHARGES}/2`]: json(charge),
    })
    open('Charges')
    await userEvent.click(await screen.findByRole('button', { name: 'Change NSE index_option stt on sell from 2026-04-01' }))
    await userEvent.click(screen.getByRole('button', { name: 'Change the row' }))
    await confirmChange('NSE index_option stt on sell at 0.15% from 2026-04-01')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ rate_pct: '0.15', applies_to: null })
  })
})

describe('AdminCostsPage: sessions', () => {
  it('enters a session with no expiring close as null', async () => {
    const sent = tables({ [`POST ${SESSIONS}`]: json(session, 201) })
    open('Sessions')
    await userEvent.selectOptions(screen.getByLabelText('Exchange'), 'BSE')
    fireEvent.change(screen.getByLabelText('Open'), { target: { value: '09:15:00' } })
    fireEvent.change(screen.getByLabelText('Close'), { target: { value: '15:30:00' } })
    fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-01-01' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enter the session' }))
    await confirmChange('BSE fo 09:15:00 to 15:30:00 from 2026-01-01')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({
      exchange: 'BSE',
      segment: 'fo',
      open: '09:15:00',
      close: '15:30:00',
      expiring_index_close: null,
      effective_from: '2026-01-01',
      note: null,
    })
  })

  it('verifies a session', async () => {
    const sent = tables({
      [`GET ${SESSIONS}`]: json({ items: [session] }),
      [`POST ${SESSIONS}/3/verify`]: json({ ...session, verified: true }),
    })
    open('Sessions')
    await userEvent.click(await screen.findByRole('button', { name: 'Verify BSE fo from 2026-01-01' }))
    await confirmChange('BSE fo from 2026-01-01')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].path).toBe(`${SESSIONS}/3/verify`)
  })
})
