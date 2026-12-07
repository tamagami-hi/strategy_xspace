import { fireEvent, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { AdminSpecialSessionsPage } from '../../../src/pages/admin/AdminSpecialSessionsPage'
import { changes, confirmChange, json, me, renderWithClient, serve } from './serve'

const SPECIAL = '/api/v1/admin/special-sessions'
const MUHURAT = {
  id: 4,
  date: '2026-11-08',
  exchange: 'NSE',
  segment: 'fo',
  open: '18:00:00',
  close: '19:15:00',
  label: 'Muhurat',
  source: 'NSE circular',
  note: '',
  entered_by: { username: 'admin' },
  entered_ts: 0,
}

describe('AdminSpecialSessionsPage', () => {
  it('says no day has hours of its own while none is entered, then enters one', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${SPECIAL}`]: json({ items: [] }),
      [`POST ${SPECIAL}`]: json(MUHURAT, 201),
    })
    renderWithClient(<AdminSpecialSessionsPage />)
    expect(await screen.findByText(/No special session is entered/)).toBeInTheDocument()
    fireEvent.change(screen.getByLabelText('Date'), { target: { value: '2026-11-08' } })
    await userEvent.selectOptions(screen.getByLabelText('Segment'), 'fo')
    fireEvent.change(screen.getByLabelText('Opens'), { target: { value: '18:00' } })
    fireEvent.change(screen.getByLabelText('Closes'), { target: { value: '19:15' } })
    await userEvent.type(screen.getByLabelText('Label'), 'Muhurat')
    await userEvent.type(screen.getByLabelText('Source'), 'NSE circular')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the special session' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Enter the NSE fo special session on 2026-11-08, 18:00 to 19:15, Muhurat')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: SPECIAL,
      csrf: 'the-csrf',
      body: {
        date: '2026-11-08',
        exchange: 'NSE',
        segment: 'fo',
        open: '18:00',
        close: '19:15',
        label: 'Muhurat',
        source: 'NSE circular',
        note: '',
      },
    })
  })

  it('lists each special session with its hours and removes one by its id', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${SPECIAL}`]: json({ items: [MUHURAT] }),
      [`DELETE ${SPECIAL}/4`]: () => new Response(null, { status: 204 }),
    })
    renderWithClient(<AdminSpecialSessionsPage />)
    expect(await screen.findByRole('cell', { name: '18:00:00 to 19:15:00' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Remove NSE fo 2026-11-08' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Remove the NSE fo special session on 2026-11-08, Muhurat')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)).toEqual([{ method: 'DELETE', path: `${SPECIAL}/4`, csrf: 'the-csrf', body: undefined }])
  })
})
