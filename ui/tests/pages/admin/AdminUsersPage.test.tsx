import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { type Route, changes, confirmChange, json } from './serve'

const ACCOUNTS = '/api/v1/admin/users?limit=500'
const GIB = 1024 ** 3
const account = (username: string, mustChange: boolean) => ({
  id: username,
  username,
  email: `${username}@example.com`,
  role: 'user',
  active: true,
  must_change_password: mustChange,
  storage_quota_bytes: null,
  created_ts: 0,
  last_login_ts: null,
})
const admin = { ...account('admin', false), role: 'admin' }
const list = (...items: unknown[]) => json({ items, next_cursor: null, total: items.length })
const audit = (action: string, actor: string) => `GET /api/v1/admin/audit?action=${action}&actor=${actor}&limit=20`
const signIn = (id: number, action: string, at: number) => ({
  id,
  at_ts: at,
  actor_id: null,
  actor_username: 'ann',
  action,
  target_kind: null,
  target_id: null,
  access_email: 'ann@example.com',
  address: '10.0.0.5',
  detail: null,
})

function noSignIns(username: string): Record<string, Route> {
  const none = json({ items: [], next_cursor: null, total: 0 })
  return {
    [audit('sign_in', username)]: none,
    [audit('sign_in_failed', username)]: none,
  }
}

async function manage(routes: Record<string, Route>, username = 'ann') {
  const rendered = renderAt('/admin/users', { ...noSignIns(username), ...routes })
  await userEvent.click(await screen.findByRole('button', { name: `Manage ${username}` }))
  return rendered
}

describe('AdminUsersPage', () => {
  it('lists the accounts and creates one, showing its first password', async () => {
    const { sent } = renderAt('/admin/users', {
      [`GET ${ACCOUNTS}`]: list(admin, account('newcomer', true)),
      'POST /api/v1/admin/users': json({ user: account('teammate', true), one_time_password: 'once-only-secret' }, 201),
    })
    expect(await screen.findByText('newcomer')).toBeInTheDocument()
    expect(screen.getByText('first password not changed')).toBeInTheDocument()
    await screen.findByText('admin@example.com')
    await userEvent.type(screen.getByLabelText('Username'), 'teammate')
    await userEvent.type(screen.getByLabelText('Google email'), 'teammate@example.com')
    await userEvent.click(screen.getByRole('button', { name: 'Create the user' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Create the account teammate, bound to teammate@example.com')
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
    renderAt('/admin/users', {
      [`GET ${ACCOUNTS}`]: list(),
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
    await userEvent.type(await screen.findByLabelText('Username'), 'x')
    await userEvent.type(screen.getByLabelText('Google email'), 'x@example.com')
    await userEvent.click(screen.getByRole('button', { name: 'Create the user' }))
    await confirmChange('x@example.com')
    expect(await screen.findByText('the account is refused')).toBeInTheDocument()
    expect(screen.getByText('username: 3 to 32 characters')).toBeInTheDocument()
  })

  it('links each user to their work and shows when they last signed in', async () => {
    renderAt('/admin/users', {
      [`GET ${ACCOUNTS}`]: list({ ...account('ann', false), last_login_ts: 1_793_449_800_000 }),
    })
    expect(await screen.findByRole('link', { name: 'ann' })).toHaveAttribute('href', '/admin/users/ann')
    expect(screen.getByText('2026-10-31 18:00')).toBeInTheDocument()
  })

  it('says a disabled account is disabled even before its first password is changed', async () => {
    renderAt('/admin/users', { [`GET ${ACCOUNTS}`]: list({ ...account('ann', true), active: false }) })
    expect(await screen.findByText('disabled')).toBeInTheDocument()
  })

  it('offers nothing on the admin account, which changes only on the VPS', async () => {
    renderAt('/admin/users', { [`GET ${ACCOUNTS}`]: list(admin) })
    expect(await screen.findByText('changes only on the VPS')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Manage admin' })).not.toBeInTheDocument()
  })

  it('disables a user, saying their sessions end', async () => {
    const { sent } = await manage({
      [`GET ${ACCOUNTS}`]: list(account('ann', false)),
      'PATCH /api/v1/admin/users/ann': json({ ...account('ann', false), active: false }),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Disable ann' }))
    await confirmChange('Disable ann: their sessions end at once')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'PATCH',
      path: '/api/v1/admin/users/ann',
      csrf: 'the-csrf',
      body: { active: false },
    })
  })

  it('enables a disabled user', async () => {
    const { sent } = await manage({
      [`GET ${ACCOUNTS}`]: list({ ...account('ann', false), active: false }),
      'PATCH /api/v1/admin/users/ann': json(account('ann', false)),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Enable ann' }))
    await confirmChange('Enable ann')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ active: true })
  })

  it('resets a password and shows the new one once', async () => {
    const { sent } = await manage({
      [`GET ${ACCOUNTS}`]: list(account('ann', false)),
      'POST /api/v1/admin/users/ann/reset-password': json({ user: account('ann', true), one_time_password: 'fresh-secret' }),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Reset the password of ann' }))
    await confirmChange(/Reset the password of ann: their sessions end/)
    expect(await screen.findByRole('status')).toHaveTextContent('The new password of ann, shown only now: fresh-secret')
    expect(changes(sent)[0].path).toBe('/api/v1/admin/users/ann/reset-password')
  })

  it('rebinds the email, naming both', async () => {
    const { sent } = await manage({
      [`GET ${ACCOUNTS}`]: list(account('ann', false)),
      'PATCH /api/v1/admin/users/ann': json(account('ann', false)),
    })
    await userEvent.clear(screen.getByLabelText('Bound Google email'))
    await userEvent.type(screen.getByLabelText('Bound Google email'), 'ann@gmail.example')
    await userEvent.click(screen.getByRole('button', { name: 'Rebind the email' }))
    await confirmChange('Rebind ann from ann@example.com to ann@gmail.example: their sessions end at once')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ email: 'ann@gmail.example' })
  })

  it('shows the refusal of an email that is taken', async () => {
    await manage({
      [`GET ${ACCOUNTS}`]: list(account('ann', false)),
      'PATCH /api/v1/admin/users/ann': json({ error: { code: 'conflict', message: 'a@b.c is another account\'s' } }, 409),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Rebind the email' }))
    await confirmChange('Rebind ann')
    expect(await screen.findByRole('alert')).toHaveTextContent("a@b.c is another account's")
  })

  it('sets a storage quota typed in GiB as whole bytes', async () => {
    const { sent } = await manage({
      [`GET ${ACCOUNTS}`]: list(account('ann', false)),
      'PATCH /api/v1/admin/users/ann': json(account('ann', false)),
    })
    await userEvent.type(screen.getByLabelText('Storage quota, GiB'), '1.5')
    await userEvent.click(screen.getByRole('button', { name: 'Set the quota' }))
    await confirmChange('Set the storage quota of ann to 1.5 GiB')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ storage_quota_bytes: 1.5 * GIB })
  })

  it('puts a user back on the default quota with an empty field', async () => {
    const { sent } = await manage({
      [`GET ${ACCOUNTS}`]: list({ ...account('ann', false), storage_quota_bytes: 2 * GIB }),
      'PATCH /api/v1/admin/users/ann': json(account('ann', false)),
    })
    expect(screen.getByRole('cell', { name: '2.00 GiB' })).toBeInTheDocument()
    await userEvent.clear(screen.getByLabelText('Storage quota, GiB'))
    await userEvent.click(screen.getByRole('button', { name: 'Set the quota' }))
    await confirmChange('Put ann back on the default storage quota')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ storage_quota_bytes: null })
  })

  it('shows sign-ins and refused attempts, newest first', async () => {
    await manage({
      [`GET ${ACCOUNTS}`]: list(account('ann', false)),
      [audit('sign_in', 'ann')]: json({ items: [signIn(4, 'sign_in', 1_793_449_800_000)], next_cursor: null, total: 1 }),
      [audit('sign_in_failed', 'ann')]: json({
        items: [signIn(5, 'sign_in_failed', 1_793_449_860_000)],
        next_cursor: null,
        total: 1,
      }),
    })
    const table = await screen.findByRole('table', { name: 'Sign-ins of ann' })
    await within(table).findByText('refused')
    const rows = within(table).getAllByRole('row')
    expect(rows[1]).toHaveTextContent('2026-10-31 18:01')
    expect(rows[1]).toHaveTextContent('refused')
    expect(rows[2]).toHaveTextContent('signed in')
    expect(rows[2]).toHaveTextContent('ann@example.com')
    expect(rows[2]).toHaveTextContent('10.0.0.5')
  })

  it('says when no sign-in is recorded', async () => {
    await manage({ [`GET ${ACCOUNTS}`]: list(account('ann', false)) })
    expect(await screen.findByText('No sign-in is recorded')).toBeInTheDocument()
  })
})
