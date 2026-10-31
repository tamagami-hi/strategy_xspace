import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { changes } from '../admin/serve'
import { renderAt, signedIn } from '../../support/routed'

const CHANGE = '/api/v1/auth/change-password'

describe('ChangePasswordPage', () => {
  it('changes the password with the current one and goes home', async () => {
    let changed = false
    const { sent, router } = renderAt('/change-password', {
      'GET /api/v1/auth/me': (body) => signedIn('user', !changed)(body),
      [`POST ${CHANGE}`]: () => {
        changed = true
        return new Response(null, { status: 204 })
      },
    })
    await userEvent.type(await screen.findByLabelText('Current password'), 'the one-time password')
    await userEvent.type(screen.getByLabelText('New password'), 'a new password of mine')
    await userEvent.type(screen.getByLabelText('New password again'), 'a new password of mine')
    await userEvent.click(screen.getByRole('button', { name: 'Change the password' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/'))
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: CHANGE,
        csrf: 'the-csrf',
        body: { current_password: 'the one-time password', new_password: 'a new password of mine' },
      },
    ])
  })

  it('refuses two new passwords that differ before sending anything', async () => {
    const { sent } = renderAt('/change-password', { 'GET /api/v1/auth/me': signedIn('user', true) })
    await userEvent.type(await screen.findByLabelText('Current password'), 'old')
    await userEvent.type(screen.getByLabelText('New password'), 'a new password of mine')
    await userEvent.type(screen.getByLabelText('New password again'), 'another password')
    await userEvent.click(screen.getByRole('button', { name: 'Change the password' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The two new passwords differ')
    expect(changes(sent)).toEqual([])
  })
})
