import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render } from '@testing-library/react'
import type { ReactNode } from 'react'
import { vi } from 'vitest'
import type { Reminder } from '../../../src/api/types'
export interface Sent {
  method: string
  path: string
  csrf: string | null
  body: unknown
}
export type Route = (body: unknown) => Response
export function serve(routes: Record<string, Route>) {
  const sent: Sent[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: string, init?: RequestInit) => {
      const method = init?.method ?? 'GET'
      const csrf = new Headers(init?.headers).get('X-SSP-CSRF')
      const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined
      sent.push({ method, path: input, csrf, body })
      const route = routes[`${method} ${input}`]
      return route ? route(body) : Response.json({ error: { code: 'not_found', message: 'not found' } }, { status: 404 })
    }),
  )
  return sent
}
export function me(reminders: Reminder[] = []): Route {
  return () =>
    Response.json({
      user: { id: 'u1', username: 'admin', email: 'admin@example.com', role: 'admin', must_change_password: false },
      csrf_token: 'the-csrf',
      access_email: 'admin@example.com',
      session_expires_ts: 0,
      reminders,
    })
}
export function json(value: unknown, status = 200): Route {
  return () => Response.json(value, { status })
}
export function renderWithClient(node: ReactNode) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } })
  return render(<QueryClientProvider client={client}>{node}</QueryClientProvider>)
}
export function changes(sent: Sent[]) {
  return sent.filter((each) => each.method !== 'GET')
}
