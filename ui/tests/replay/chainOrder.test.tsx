import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Chain } from '../../src/api/types/market'

const reads = vi.hoisted(() => ({ pending: [] as { id: string; ts: number; resolve: (chain: unknown) => void; reject: (error: Error) => void }[] }))

vi.mock('../../src/api/queries/replay', () => ({
  readReplayChain: (id: string, ts: number) =>
    new Promise((resolve, reject) => {
      reads.pending.push({ id, ts, resolve, reject })
    }),
}))

import { useChainFeed } from '../../src/replay/useChainFeed'

const T0 = Date.UTC(2026, 9, 29, 3, 45)

function chainAt(ts: number): Chain {
  return { ts, spot_paise: 1, vix_x100: null, expiry: null, forward_paise: null, risk_free_rate_ppb: null, strikes: [] }
}

describe('the replay chain in order (rule 6)', () => {
  beforeEach(() => {
    reads.pending = []
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  const feed = (initial: { replay: string; version: number; ts: number }) =>
    renderHook(({ replay, version, ts }) => useChainFeed(replay, true, version, ts), { initialProps: initial })

  const settle = async (at: number) => {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(at)
    })
  }

  it('keeps a newer chain when an older answer arrives after it', async () => {
    const { result, rerender } = feed({ replay: 'r1', version: 1, ts: T0 })
    await settle(0)
    rerender({ replay: 'r1', version: 2, ts: T0 + 60_000 })
    await settle(1_100)
    expect(reads.pending).toHaveLength(2)
    const [older, newer] = reads.pending
    await act(async () => {
      newer.resolve(chainAt(T0 + 60_000))
      await Promise.resolve()
    })
    await act(async () => {
      older.resolve(chainAt(T0))
      await Promise.resolve()
    })
    expect(result.current.chain?.ts).toBe(T0 + 60_000)
  })

  it('reports no failure of an older read over a newer chain', async () => {
    const { result, rerender } = feed({ replay: 'r1', version: 1, ts: T0 })
    await settle(0)
    rerender({ replay: 'r1', version: 2, ts: T0 + 60_000 })
    await settle(1_100)
    const [older, newer] = reads.pending
    await act(async () => {
      newer.resolve(chainAt(T0 + 60_000))
      await Promise.resolve()
    })
    await act(async () => {
      older.reject(new Error('too late to matter'))
      await Promise.resolve()
    })
    expect(result.current.problem).toBeNull()
  })

  it('shows no chain of the last replay once the replay changes, and ignores its late answer', async () => {
    const { result, rerender } = feed({ replay: 'r1', version: 1, ts: T0 })
    await settle(0)
    await act(async () => {
      reads.pending[0].resolve(chainAt(T0))
      await Promise.resolve()
    })
    expect(result.current.chain?.ts).toBe(T0)
    rerender({ replay: 'r2', version: 1, ts: T0 })
    expect(result.current.chain).toBeNull()
    await settle(1_100)
    const answer = reads.pending.at(-1)
    expect(answer?.id).toBe('r2')
  })

  it('still takes an answer newer than the last shown, while a newer read is out', async () => {
    const { result, rerender } = feed({ replay: 'r1', version: 1, ts: T0 })
    await settle(0)
    rerender({ replay: 'r1', version: 2, ts: T0 + 60_000 })
    await settle(1_100)
    await act(async () => {
      reads.pending[0].resolve(chainAt(T0))
      await Promise.resolve()
    })
    expect(result.current.chain?.ts).toBe(T0)
  })

  it('reads the second the clock shows when the read goes out', async () => {
    const { rerender } = feed({ replay: 'r1', version: 1, ts: T0 })
    await settle(0)
    rerender({ replay: 'r1', version: 2, ts: T0 + 5_000 })
    rerender({ replay: 'r1', version: 2, ts: T0 + 6_000 })
    await settle(1_100)
    expect(reads.pending.at(-1)?.ts).toBe(T0 + 6_000)
  })
})
