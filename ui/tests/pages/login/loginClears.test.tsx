import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { meKey } from '../../../src/api/queries/admin'
import { type Route, json } from '../admin/serve'
import { RANGE, SETUP, strategyRoutes } from '../runs/setupFixtures'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt, signedIn, signedOut } from '../../support/routed'

const RUNS = ['runs', 'list']
const IDS = { ann: 'u1', ben: 'u2' } as const

type Name = keyof typeof IDS
type Routed = ReturnType<typeof renderAt>['router']

function account(name: Name) {
  return { id: IDS[name], username: name, role: 'user', must_change_password: false }
}

function tab(first: Name) {
  let who: Name | null = first
  const routes: Record<string, Route> = {
    ...strategyRoutes(),
    [`GET /api/v1/market/underlyings${RANGE}`]: json(CATALOGUE),
    'GET /api/v1/auth/identity': json({ access_email: 'desk@example.com' }),
    'GET /api/v1/auth/me': (body) =>
      who === null
        ? signedOut(body)
        : Response.json({ user: account(who), csrf_token: 'the-csrf', access_email: 'desk@example.com', session_expires_ts: 0, reminders: [] }),
    'POST /api/v1/auth/login': (body) => {
      who = (body as { username: Name }).username
      return Response.json({ user: account(who), csrf_token: 'the-csrf' })
    },
  }
  return { routes, end: () => (who = null) }
}

function newRunLink() {
  return within(screen.getByRole('navigation', { name: 'Pages' })).getByRole('link', { name: 'New run' })
}

async function leaveASetup(router: Routed) {
  await userEvent.type(await screen.findByLabelText('Capital, ₹'), '500000')
  await act(() => router.navigate({ to: '/strategies' }))
  expect(newRunLink()).toHaveAttribute('href', SETUP)
}

async function signIn(name: Name, router: Routed) {
  await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
  await userEvent.type(await screen.findByLabelText('Username'), name)
  await userEvent.type(screen.getByLabelText('Password'), 'a long enough password')
  await userEvent.click(screen.getByRole('button', { name: 'Sign in' }))
  await waitFor(() => expect(router.state.location.pathname).toBe('/'))
}

async function setupCapital(router: Routed) {
  await act(() => router.navigate({ to: '/runs/new', search: { strategy: 's1', version: 1 } }))
  return screen.findByLabelText('Capital, ₹')
}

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

describe('what a page keeps belongs to the user signed in', () => {
  it('is forgotten when the session read finds the session ended without Sign out', async () => {
    const { routes, end } = tab('ann')
    const { router, client } = renderAt(SETUP, routes)
    await leaveASetup(router)
    end()
    await act(() => client.invalidateQueries({ queryKey: meKey }))
    await signIn('ben', router)
    expect(newRunLink()).toHaveAttribute('href', '/runs/new')
    expect(await setupCapital(router)).toHaveValue('')
  })

  it('is forgotten when another user signs in over a session never seen to end', async () => {
    const { routes } = tab('ann')
    const { router } = renderAt(SETUP, routes)
    await leaveASetup(router)
    await act(() => router.navigate({ to: '/login' }))
    await signIn('ben', router)
    expect(newRunLink()).toHaveAttribute('href', '/runs/new')
    expect(await setupCapital(router)).toHaveValue('')
  })

  it('is kept for the same user signing in again', async () => {
    const { routes } = tab('ann')
    const { router } = renderAt(SETUP, routes)
    await leaveASetup(router)
    await act(() => router.navigate({ to: '/login' }))
    await signIn('ann', router)
    expect(newRunLink()).toHaveAttribute('href', SETUP)
    expect(await setupCapital(router)).toHaveValue('500000')
  })
})
