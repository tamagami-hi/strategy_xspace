import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { type Removable, useRemoval } from '../../../src/api/queries/removal'
import { type Route, json, me, serve } from '../../pages/admin/serve'

const SHOWN = [
  ['run-list'],
  ['run-list', 'strategy', 's1'],
  ['runs', 'other'],
  ['runs', 'other', 'adjustments'],
  ['sweeps', 'list'],
  ['sweeps', 'strategy', 's1'],
  ['sweeps', 'other'],
  ['analyses', 'list'],
  ['analyses', 'other'],
  ['strategies', 'list', false],
  ['strategies', 'list', true],
  ['strategies', 'other'],
  ['jobs'],
  ['shared'],
  ['compare', ['a', 'b'], {}],
  ['admin', 'usage'],
]
const ELSEWHERE = [['auth', 'me'], ['market', 'underlyings', null, null], ['brokerage-plans'], ['admin', 'settings']]
const REMOVED = () => new Response(null, { status: 204 })

function hook(what: Removable, answer: Route, done = vi.fn()) {
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity }, mutations: { retry: false } } })
  for (const key of [...SHOWN, ...ELSEWHERE, [what, 'x1'], [what, 'x1', 'part']]) {
    client.setQueryData(key, key[0] === 'auth' ? { csrf_token: 'the-csrf' } : 'shown')
  }
  const sent = serve({
    'GET /api/v1/auth/me': me(),
    [`DELETE /api/v1/${what}/x1`]: answer,
    [`DELETE /api/v1/${what}/x1?results=true`]: answer,
  })
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={client}>{children}</QueryClientProvider>
  )
  const { result } = renderHook(() => useRemoval(what, 'x1', done), { wrapper })
  const marked = (keys: unknown[][]) => keys.filter((key) => client.getQueryState(key)?.isInvalidated)
  return { client, result, sent, done, marked }
}

describe.each<Removable>(['runs', 'sweeps', 'analyses', 'strategies'])('removing one of the %s', (what) => {
  it('sends the removal with the CSRF token, then forgets it and marks everything that showed it to be read again', async () => {
    const { client, result, sent, done, marked } = hook(what, REMOVED)
    await act(() => result.current.mutateAsync(''))
    expect(sent.at(-1)).toEqual({ method: 'DELETE', path: `/api/v1/${what}/x1`, csrf: 'the-csrf', body: undefined })
    expect(done).toHaveBeenCalledOnce()
    expect(client.getQueryData([what, 'x1'])).toBeUndefined()
    expect(client.getQueryData([what, 'x1', 'part'])).toBeUndefined()
    expect(marked(SHOWN)).toEqual(SHOWN)
    expect(marked(ELSEWHERE)).toEqual([])
  })

  it('leaves the page first, so nothing of it is read again', async () => {
    const order: string[] = []
    const done = vi.fn(async () => {
      order.push(`left with ${String(clientOf.client.getQueryData([what, 'x1']))}`)
    })
    const clientOf = hook(what, REMOVED, done)
    await act(() => clientOf.result.current.mutateAsync(''))
    expect(order).toEqual(['left with shown'])
  })

  it('changes nothing on a refusal, and marks the lists when it is already gone', async () => {
    const conflict = hook(what, json({ error: { code: 'conflict', message: 'it stays' } }, 409))
    act(() => conflict.result.current.mutate(''))
    await waitFor(() => expect(conflict.result.current.error?.message).toBe('it stays'))
    expect(conflict.done).not.toHaveBeenCalled()
    expect(conflict.client.getQueryData([what, 'x1'])).toBe('shown')
    expect(conflict.marked(SHOWN)).toEqual([])
    const gone = hook(what, json({ error: { code: 'not_found', message: 'not found' } }, 404))
    act(() => gone.result.current.mutate(''))
    await waitFor(() => expect(gone.marked(SHOWN)).toEqual(SHOWN))
    expect(gone.done).not.toHaveBeenCalled()
  })
})

it('sends the query it is given', async () => {
  const { result, sent } = hook('strategies', REMOVED)
  await act(() => result.current.mutateAsync('?results=true'))
  expect(sent.at(-1)?.path).toBe('/api/v1/strategies/x1?results=true')
})
