import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { LiveStatus } from '../../../src/api/types/live'
import { useServerTime } from '../../../src/whatif/live/useServerTime'
import { LIVE, WAITING, at } from './statuses'

const HERE = Date.parse('2030-05-05T00:00:00Z')

describe("the server's clock between two answers", () => {
  beforeEach(() => {
    vi.useFakeTimers({ now: HERE })
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  function clock(first: LiveStatus | undefined, readAt = HERE) {
    const { result, rerender } = renderHook(({ status, read }) => useServerTime(status, read), { initialProps: { status: first, read: readAt } })
    return {
      now: () => result.current,
      told: (status: LiveStatus) => rerender({ status, read: Date.now() }),
      passes: (seconds: number) => act(() => vi.advanceTimersByTime(seconds * 1000)),
    }
  }

  it('stands at the last answer until the session opens or closes, whatever the clock of this computer says', () => {
    const { now, passes } = clock({ ...WAITING, now_ts: at('09:14:30') })
    passes(29)
    expect(now()).toBe(at('09:14:30'))
    passes(1)
    expect(now()).toBe(at('09:15'))
    passes(6 * 3600 + 14 * 60 + 59)
    expect(now()).toBe(at('09:15'))
    passes(1)
    expect(now()).toBe(at('15:30'))
  })

  it('counts the time since an answer that is older than the page', () => {
    const { now, passes } = clock({ ...WAITING, now_ts: at('09:14:30') }, HERE - 25_000)
    passes(4)
    expect(now()).toBe(at('09:14:30'))
    passes(1)
    expect(now()).toBe(at('09:15'))
  })

  it('goes by every new answer, and never back behind an opening it has seen', () => {
    const { now, passes, told } = clock({ ...WAITING, now_ts: at('09:14:30') })
    passes(10)
    told({ ...WAITING, now_ts: at('09:14:55') })
    passes(5)
    expect(now()).toBe(at('09:15'))
    told({ ...WAITING, now_ts: at('09:14:59') })
    expect(now()).toBe(at('09:15'))
    told({ ...LIVE, now_ts: at('09:46') })
    expect(now()).toBe(at('09:46'))
  })

  it('stands still without an answer', () => {
    const { now, passes } = clock(undefined)
    passes(3600)
    expect(now()).toBe(0)
  })
})
