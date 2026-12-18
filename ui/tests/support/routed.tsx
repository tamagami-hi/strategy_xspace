import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider, createMemoryHistory } from '@tanstack/react-router'
import { render } from '@testing-library/react'
import type { MarketStatus } from '../../src/api/types'
import { createAppRouter } from '../../src/router'
import { type Later, type Route, json, me, serve } from '../pages/admin/serve'

export const CLOSED: MarketStatus = {
  trading_day: false,
  session_open: false,
  opens_ts: null,
  closes_ts: null,
  hold_on: false,
  work_held: false,
  held_jobs: 0,
  queued_work_starts_ts: null,
  holidays_entered: true,
}

export function signedIn(role: 'admin' | 'user' = 'user', mustChange = false): Route {
  return () =>
    Response.json({
      user: { id: 'u1', username: 'ann', role, must_change_password: mustChange },
      csrf_token: 'the-csrf',
      access_email: 'ann@example.com',
      session_expires_ts: 0,
      reminders: [],
    })
}

export const signedOut: Route = () =>
  Response.json({ error: { code: 'session_expired', message: 'no session is signed in' } }, { status: 401 })

function testClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } })
}

export function renderAt(path: string, routes: Record<string, Route | Later>, client: QueryClient = testClient()) {
  const sent = serve({
    'GET /api/v1/auth/me': me(),
    'GET /api/v1/market/status': json(CLOSED),
    'GET /api/v1/brokerage-plans': json({ items: [] }),
    'GET /health': json({ status: 'ok', db: 'ok', version: '0.1.0' }),
    ...routes,
  })
  const router = createAppRouter(createMemoryHistory({ initialEntries: [path] }))
  const view = render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  )
  return { sent, router, client, view }
}
