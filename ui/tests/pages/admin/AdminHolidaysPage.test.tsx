import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { AdminHolidaysPage } from '../../../src/pages/admin/AdminHolidaysPage'
import { changes, confirmChange, json, me, renderWithClient, serve } from './serve'
const HOLIDAYS = '/api/v1/admin/holidays'
const WEEKEND = '/api/v1/admin/weekend-sessions'
const NONE = { [`GET ${HOLIDAYS}`]: json({ items: [] }), [`GET ${WEEKEND}`]: json({ items: [] }) }
async function entered(form: string, date: string, exchange: string, description: string, source: string) {
  const fields = within(screen.getByRole('form', { name: form }))
  fireEvent.change(fields.getByLabelText('Date'), { target: { value: date } })
  await userEvent.selectOptions(fields.getByLabelText('Exchange'), exchange)
  await userEvent.type(fields.getByLabelText('Description'), description)
  await userEvent.type(fields.getByLabelText('Source'), source)
}
describe('AdminHolidaysPage', () => {
  it('says every weekday is held while none is entered, then enters one', async () => {
    const sent = serve({ 'GET /api/v1/auth/me': me(), ...NONE, [`POST ${HOLIDAYS}`]: json({}, 201) })
    renderWithClient(<AdminHolidaysPage />)
    expect(await screen.findByText(/holds work on every weekday/)).toBeInTheDocument()
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
    await entered('Enter a holiday', '2026-11-09', 'BSE', 'Diwali', 'BSE notice')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the holiday' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Enter the BSE holiday on 2026-11-09, Diwali')
    await screen.findByText(/holds work on every weekday/)
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: HOLIDAYS,
        csrf: 'the-csrf',
        body: { date: '2026-11-09', exchange: 'BSE', description: 'Diwali', source: 'BSE notice' },
      },
    ])
  })
  it('removes a holiday by its id', async () => {
    const holiday = {
      id: 3,
      date: '2026-11-09',
      exchange: 'NSE',
      description: 'Diwali',
      source: 'NSE circular',
      entered_by: { username: 'admin' },
      entered_ts: 0,
    }
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      ...NONE,
      [`GET ${HOLIDAYS}`]: json({ items: [holiday] }),
      [`DELETE ${HOLIDAYS}/3`]: () => new Response(null, { status: 204 }),
    })
    renderWithClient(<AdminHolidaysPage />)
    await userEvent.click(await screen.findByRole('button', { name: 'Remove NSE 2026-11-09' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Remove the NSE holiday on 2026-11-09, Diwali')
    await screen.findByText('NSE circular')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: `${HOLIDAYS}/3`, csrf: 'the-csrf', body: undefined }])
  })
  it('enters a full weekend session beside the holidays and lists it in its own table', async () => {
    const budget = {
      id: 5,
      date: '2025-02-01',
      exchange: 'NSE',
      description: 'Union Budget',
      source: 'NSE circular',
      entered_by: { username: 'admin' },
      entered_ts: 0,
    }
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      ...NONE,
      [`GET ${WEEKEND}`]: json({ items: [budget] }),
      [`POST ${WEEKEND}`]: json(budget, 201),
    })
    renderWithClient(<AdminHolidaysPage />)
    const table = await screen.findByRole('table', { name: 'Full weekend sessions' })
    expect(await within(table).findByText('Union Budget')).toBeInTheDocument()
    expect(screen.getByText(/holds work on every weekday/)).toBeInTheDocument()
    await entered('Enter a full weekend session', '2025-02-01', 'NSE', 'Union Budget', 'NSE circular')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the full weekend session' }))
    await confirmChange('Enter the NSE full weekend session on 2025-02-01, Union Budget')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toMatchObject({
      method: 'POST',
      path: WEEKEND,
      body: { date: '2025-02-01', exchange: 'NSE', description: 'Union Budget', source: 'NSE circular' },
    })
  })
})
