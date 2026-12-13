import { renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { useMtmLine } from '../../src/simulator/useMtmLine'

describe('the book’s MTM line (Q126)', () => {
  it('holds each second watched since the day opened, and cuts back to the second a seek back reached', () => {
    const { result, rerender } = renderHook(({ ts, total }) => useMtmLine(ts, total), { initialProps: { ts: 1_000, total: 100 as number | null } })
    rerender({ ts: 2_000, total: 150 })
    rerender({ ts: 3_000, total: null })
    rerender({ ts: 4_000, total: 300 })
    expect(result.current).toEqual([
      { ts: 1_000, value: 100 },
      { ts: 2_000, value: 150 },
      { ts: 3_000, value: null },
      { ts: 4_000, value: 300 },
    ])
    rerender({ ts: 2_000, total: 140 })
    expect(result.current).toEqual([
      { ts: 1_000, value: 100 },
      { ts: 2_000, value: 140 },
    ])
    rerender({ ts: 5_000, total: 500 })
    expect(result.current.map((point) => point.ts)).toEqual([1_000, 2_000, 5_000])
  })
})
