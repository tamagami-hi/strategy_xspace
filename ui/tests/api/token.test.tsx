import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { describe, expect, it } from 'vitest'
import { useSend } from '../../src/api/queries/admin'
import { changes, json, me, serve } from '../pages/admin/serve'

function wrapper({ children }: { children: ReactNode }) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } })
  return <QueryClientProvider client={client}>{children}</QueryClientProvider>
}

const write = () => useSend<{ name: string }, unknown>('POST', () => '/api/v1/thing', (input) => input, [])

describe('a write and its CSRF token', () => {
  it('waits for the token rather than sending an empty one', async () => {
    let answer: (reply: Response) => void = () => {}
    const sent = serve({
      'GET /api/v1/auth/me': (() => new Promise((done) => (answer = done))) as never,
      'POST /api/v1/thing': json({ ok: true }),
    })
    const { result } = renderHook(write, { wrapper })
    result.current.mutate({ name: 'early' })
    await waitFor(() => expect(sent.some((each) => each.path === '/api/v1/auth/me')).toBe(true))
    expect(changes(sent)).toEqual([])
    answer(me()(undefined))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].csrf).toBe('the-csrf')
  })

  it('sends nothing, and fails plainly, when the token cannot be read', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': json({ error: { code: 'session_expired', message: 'no session is signed in' } }, 401),
      'POST /api/v1/thing': json({ ok: true }),
    })
    const { result } = renderHook(write, { wrapper })
    result.current.mutate({ name: 'early' })
    await waitFor(() => expect(result.current.isError).toBe(true))
    expect(result.current.error?.message).toBe('no session is signed in')
    expect(changes(sent)).toEqual([])
  })
})
