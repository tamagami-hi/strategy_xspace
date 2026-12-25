import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { ToDo } from '../../../src/api/types/toDo'
import { renderAt } from '../../support/routed'
import { type Route, changes, confirmChange, json } from './serve'

const LOOKED_AT = '/api/v1/admin/charges/looked-at'
const DUE = { kind: 'charges_to_check', from: '2027-04-01', to: '2027-05-16' } as const

function opened(toDo: () => ToDo[], routes: Record<string, Route> = {}) {
  return renderAt('/admin/costs/charges', {
    'GET /api/v1/auth/me': () =>
      Response.json({
        user: { id: 'u1', username: 'admin', role: 'admin', must_change_password: false },
        csrf_token: 'the-csrf',
        access_email: 'admin@example.com',
        session_expires_ts: 0,
        reminders: [],
        to_do: toDo(),
        unread_notifications: 0,
      }),
    'GET /api/v1/admin/charges': json({ items: [] }),
    ...routes,
  })
}

describe('the look at the charges', () => {
  it('ends for one exchange when nothing changed there, once that is confirmed', async () => {
    let exchanges = ['NSE', 'BSE']
    const { sent } = opened(() => [{ ...DUE, exchanges }], {
      [`POST ${LOOKED_AT}`]: () => {
        exchanges = ['BSE']
        return new Response(null, { status: 204 })
      },
    })
    expect(
      await screen.findByText('The charges usually change on 1 April and 1 October, and no row from 2027-04-01 to 2027-05-16 is entered yet for NSE and BSE.'),
    ).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'NSE looked at, nothing changed' }))
    expect(changes(sent)).toEqual([])
    await confirmChange("NSE's charges were looked at and nothing changed from 2027-04-01. The notifications do not ask for them again until the next time.")
    await waitFor(() =>
      expect(changes(sent)).toEqual([
        { method: 'POST', path: LOOKED_AT, csrf: 'the-csrf', body: { exchange: 'NSE', from: '2027-04-01' } },
      ]),
    )
    await waitFor(() => expect(screen.queryByRole('button', { name: 'NSE looked at, nothing changed' })).not.toBeInTheDocument())
    expect(screen.getByRole('button', { name: 'BSE looked at, nothing changed' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Notifications: 1 to do' })).toBeInTheDocument()
  })

  it('says why it was refused', async () => {
    opened(() => [{ ...DUE, exchanges: ['NSE'] }], {
      [`POST ${LOOKED_AT}`]: json({ error: { code: 'conflict', message: 'a charge was entered meanwhile' } }, 409),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'NSE looked at, nothing changed' }))
    await confirmChange("NSE's charges were looked at")
    expect(await screen.findByRole('alert')).toHaveTextContent('a charge was entered meanwhile')
  })

  it('takes no room at any other time', async () => {
    opened(() => [])
    await screen.findByRole('heading', { level: 1, name: 'Charges' })
    expect(screen.queryByText(/usually change on 1 April/)).not.toBeInTheDocument()
  })
})
