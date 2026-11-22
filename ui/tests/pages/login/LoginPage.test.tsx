import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { ApiError } from '../../../src/api/client'
import { loginProblem } from '../../../src/pages/login/LoginPage'
import { changes, json } from '../admin/serve'
import { renderAt, signedIn, signedOut } from '../../support/routed'

const LOGIN = '/api/v1/auth/login'

describe('LoginPage', () => {
  it('shows the Google email the request came with and signs in with the username and password', async () => {
    let signed = false
    const { sent, router } = renderAt('/login', {
      'GET /api/v1/auth/me': (body) => (signed ? signedIn()(body) : signedOut(body)),
      'GET /api/v1/auth/identity': json({ access_email: 'ann@example.com' }),
      [`POST ${LOGIN}`]: () => {
        signed = true
        return Response.json({ user: { must_change_password: false }, csrf_token: 'the-csrf' })
      },
    })
    expect(await screen.findByText('Signed in to Google as ann@example.com')).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Username'), 'ann')
    await userEvent.type(screen.getByLabelText('Password'), 'a password of twelve')
    await userEvent.click(screen.getByRole('button', { name: 'Sign in' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/'))
    expect(changes(sent)).toEqual([
      { method: 'POST', path: LOGIN, csrf: '', body: { username: 'ann', password: 'a password of twelve' } },
    ])
    expect(await screen.findByRole('button', { name: 'Account: ann' })).toBeInTheDocument()
  })

  it('sends an account that must change its password to the change page', async () => {
    let signed = false
    const { router } = renderAt('/login', {
      'GET /api/v1/auth/me': (body) => (signed ? signedIn('user', true)(body) : signedOut(body)),
      'GET /api/v1/auth/identity': json({ access_email: 'ann@example.com' }),
      [`POST ${LOGIN}`]: () => {
        signed = true
        return Response.json({ user: { must_change_password: true }, csrf_token: 'the-csrf' })
      },
    })
    await userEvent.type(await screen.findByLabelText('Username'), 'ann')
    await userEvent.type(screen.getByLabelText('Password'), 'the one-time password')
    await userEvent.click(screen.getByRole('button', { name: 'Sign in' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/change-password'))
  })

  it('never says which of the two was wrong, and names a mismatched email', async () => {
    renderAt('/login', {
      'GET /api/v1/auth/me': signedOut,
      'GET /api/v1/auth/identity': json({ access_email: 'ann@example.com' }),
      [`POST ${LOGIN}`]: json({ error: { code: 'invalid_credentials', message: 'no' } }, 401),
    })
    await userEvent.type(await screen.findByLabelText('Username'), 'ann')
    await userEvent.type(screen.getByLabelText('Password'), 'wrong')
    await userEvent.click(screen.getByRole('button', { name: 'Sign in' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The username or password is not right')
    const mismatch = new ApiError(401, 'identity_mismatch', 'bound')
    expect(loginProblem(mismatch)).toBe(
      'This account is bound to another Google email than the one you are signed in with',
    )
    expect(loginProblem(new ApiError(429, 'rate_limited', 'Too many sign-ins, wait a minute'))).toBe(
      'Too many sign-ins, wait a minute',
    )
  })
})

describe('RequireSession', () => {
  it('sends a visitor with no session to the login page', async () => {
    const { router } = renderAt('/admin/users', {
      'GET /api/v1/auth/me': signedOut,
      'GET /api/v1/auth/identity': json({ access_email: null }),
    })
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(await screen.findByText('Not signed in to Google')).toBeInTheDocument()
  })

  it('sends an account that must change its password there first', async () => {
    const { router } = renderAt('/', { 'GET /api/v1/auth/me': signedIn('user', true) })
    await waitFor(() => expect(router.state.location.pathname).toBe('/change-password'))
  })
})
