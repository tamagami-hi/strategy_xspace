import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { paced } from '../../src/api/paced'

describe('paced', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('spaces reads that come together, so a page of figures stays under the server rate limit', async () => {
    const started: number[] = []
    const origin = Date.now()
    const reads = Array.from({ length: 4 }, (_, index) =>
      paced(async () => {
        started.push(Date.now() - origin)
        return index
      }),
    )
    await vi.advanceTimersByTimeAsync(1_000)
    expect(await Promise.all(reads)).toEqual([0, 1, 2, 3])
    expect(started.map((at, index) => (index === 0 ? 0 : at - started[index - 1]))).toEqual([0, 120, 120, 120])
  })
})
