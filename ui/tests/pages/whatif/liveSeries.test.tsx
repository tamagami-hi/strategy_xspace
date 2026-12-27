import { QueryClient, QueryClientProvider, useQuery } from '@tanstack/react-query'
import { renderHook } from '@testing-library/react'
import type { ReactNode } from 'react'
import { expect, it, vi } from 'vitest'
import { useLiveSeries } from '../../../src/pages/whatif/useLiveSeries'
import type { ReplaySession } from '../../../src/replay/useReplaySession'
import { settle, stateAt } from './desk'

const SESSION: ReplaySession = {
  id: 'r1',
  grid: { first_ts: 0, last_ts: 1, seconds: 1, gaps: [], step_seconds: 60 },
  chain: null,
  date: '2021-02-01',
  underlying: 'NIFTY',
  attached: null,
  plan: null,
}
const LIVE = { ...SESSION, live: { snapshot: false, what_if: null } }

function read(session: ReplaySession) {
  const asked = vi.fn(async () => 1)
  const client = new QueryClient()
  const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>
  const { rerender } = renderHook(
    ({ state }) => {
      useQuery({ queryKey: ['replay', 'r1', 'series', 'spot'], queryFn: asked, staleTime: Number.POSITIVE_INFINITY })
      useLiveSeries(session, state)
    },
    { wrapper, initialProps: { state: stateAt(0).what_if ?? null } },
  )
  const say = async (minutes: number, more: Parameters<typeof stateAt>[1] = {}) => {
    rerender({ state: stateAt(minutes, more).what_if ?? null })
    await settle()
    return asked.mock.calls.length
  }
  return say
}

it('reads the prices of a running day again when a minute has ended, once, with or without a picture of it', async () => {
  const say = read(LIVE)
  expect(await say(0)).toBe(1)
  expect(await say(0, { left_out: 1 })).toBe(1)
  expect(await say(1)).toBe(2)
  expect(await say(1)).toBe(2)
  const { ts } = stateAt(2)
  expect(await say(1, { refused: { reason: 'no_smile', ts } })).toBe(3)
})

it('reads the prices of a past day once', async () => {
  const say = read(SESSION)
  await say(0)
  expect(await say(5)).toBe(1)
})
