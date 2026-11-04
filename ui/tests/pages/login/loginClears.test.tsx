import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { renderAt, signedIn, signedOut } from '../../support/routed'

const RUNS = ['runs', 'list']

describe('signing in after a session expired on this tab', () => {
  it("drops the last user's cached reads, keeps nothing of theirs on screen", async () => {
    let signed = false
    const { client, router } = renderAt('/login', {
      'GET /api/v1/auth/me': (body) => (signed ? signedIn('user')(body) : signedOut(body)),
      'GET /api/v1/auth/identity': json({ access_email: 'ben@example.com' }),
      'POST /api/v1/auth/login': () => {
        signed = true
        return Response.json({ user: { id: 'u2', username: 'ben' }, csrf_token: 'the-csrf' })
      },
    })
    client.setQueryData(RUNS, [{ id: 'r1', name: "ann's run" }])
    client.setQueryData(['auth', 'identity'], { access_email: 'ben@example.com' })
    await userEvent.type(await screen.findByLabelText('Username'), 'ben')
    await userEvent.type(screen.getByLabelText('Password'), 'a long enough password')
    await userEvent.click(screen.getByRole('button', { name: 'Sign in' }))
    await waitFor(() => expect(router.state.location.pathname).not.toBe('/login'))
    expect(client.getQueryData(RUNS)).toBeUndefined()
    expect(client.getQueryData(['auth', 'identity'])).toBeDefined()
  })
})
