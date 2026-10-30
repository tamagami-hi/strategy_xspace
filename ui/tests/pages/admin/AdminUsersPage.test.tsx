import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { AdminUsersPage } from '../../../src/pages/admin/AdminUsersPage'
import { changes, json, me, renderWithClient, serve } from './serve'
const ACCOUNTS = '/api/v1/admin/users?limit=500'
const account = (username: string, mustChange: boolean) => ({
  id: username,
  username,
  email: `${username}@example.com`,
  role: 'user',
  active: true,
  must_change_password: mustChange,
  created_ts: 0,
  last_login_ts: null,
})
describe('AdminUsersPage', () => {
  it('lists the accounts and creates one, showing its first password', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${ACCOUNTS}`]: json({ items: [account('admin', false), account('newcomer', true)], next_cursor: null, total: 2 }),
      'POST /api/v1/admin/users': json({ user: account('teammate', true), one_time_password: 'once-only-secret' }, 201),
    })
    renderWithClient(<AdminUsersPage />)
    expect(await screen.findByText('newcomer')).toBeInTheDocument()
    expect(screen.getByText('first password not changed')).toBeInTheDocument()
    await screen.findByText('admin@example.com')
    await userEvent.type(screen.getByLabelText('Username'), 'teammate')
    await userEvent.type(screen.getByLabelText('Google email'), 'teammate@example.com')
    await userEvent.click(screen.getByRole('button', { name: 'Create the user' }))
    expect(await screen.findByText('once-only-secret')).toBeInTheDocument()
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: '/api/v1/admin/users',
        csrf: 'the-csrf',
        body: { username: 'teammate', email: 'teammate@example.com' },
      },
    ])
    await waitFor(() => expect(sent.filter((each) => each.path === ACCOUNTS)).toHaveLength(2))
  })
  it('shows a refusal with each detail', async () => {
    serve({
      'GET /api/v1/auth/me': me(),
      [`GET ${ACCOUNTS}`]: json({ items: [], next_cursor: null, total: 0 }),
      'POST /api/v1/admin/users': json(
        {
          error: {
            code: 'validation_failed',
            message: 'the account is refused',
            details: [{ path: 'username', problem: '3 to 32 characters' }],
          },
        },
        400,
      ),
    })
    renderWithClient(<AdminUsersPage />)
    await userEvent.type(screen.getByLabelText('Username'), 'x')
    await userEvent.type(screen.getByLabelText('Google email'), 'x@example.com')
    await userEvent.click(screen.getByRole('button', { name: 'Create the user' }))
    expect(await screen.findByText('the account is refused')).toBeInTheDocument()
    expect(screen.getByText('username: 3 to 32 characters')).toBeInTheDocument()
  })
})
