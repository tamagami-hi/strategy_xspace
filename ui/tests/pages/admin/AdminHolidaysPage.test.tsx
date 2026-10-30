import { fireEvent, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { AdminHolidaysPage } from '../../../src/pages/admin/AdminHolidaysPage'
import { changes, json, me, renderWithClient, serve } from './serve'
const HOLIDAYS = '/api/v1/admin/holidays'
describe('AdminHolidaysPage', () => {
  it('says every weekday is held while none is entered, then enters one', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${HOLIDAYS}`]: json({ items: [] }),
      [`POST ${HOLIDAYS}`]: json({}, 201),
    })
    renderWithClient(<AdminHolidaysPage />)
    expect(await screen.findByText(/holds work on every weekday/)).toBeInTheDocument()
    fireEvent.change(screen.getByLabelText('Date'), { target: { value: '2026-11-09' } })
    await userEvent.selectOptions(screen.getByLabelText('Exchange'), 'BSE')
    await userEvent.type(screen.getByLabelText('Description'), 'Diwali')
    await userEvent.type(screen.getByLabelText('Source'), 'BSE notice')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the holiday' }))
    await screen.findByText(/holds work on every weekday/)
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
      [`GET ${HOLIDAYS}`]: json({ items: [holiday] }),
      [`DELETE ${HOLIDAYS}/3`]: () => new Response(null, { status: 204 }),
    })
    renderWithClient(<AdminHolidaysPage />)
    await userEvent.click(await screen.findByRole('button', { name: 'Remove NSE 2026-11-09' }))
    await screen.findByText('NSE circular')
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: `${HOLIDAYS}/3`, csrf: 'the-csrf', body: undefined }])
  })
})
