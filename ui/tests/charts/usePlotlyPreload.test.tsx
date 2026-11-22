import { renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { usePlotlyPreload } from '../../src/charts/usePlotlyPreload'

const preload = vi.hoisted(() => vi.fn(() => Promise.resolve()))
vi.mock('../../src/charts/plotlyBundles', () => ({ preloadPlotly: preload }))

const SETTLED_MS = 3_000

describe('usePlotlyPreload', () => {
  beforeEach(() => {
    preload.mockClear()
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('loads the charts once the signed-in app has settled for a moment, not on its first page loads', () => {
    renderHook(() => usePlotlyPreload(true))
    vi.advanceTimersByTime(SETTLED_MS - 1)
    expect(preload).not.toHaveBeenCalled()
    vi.advanceTimersByTime(1)
    expect(preload).toHaveBeenCalledOnce()
  })

  it('loads nothing for a visitor not signed in, or one who leaves first', () => {
    renderHook(() => usePlotlyPreload(false))
    const { unmount } = renderHook(() => usePlotlyPreload(true))
    unmount()
    vi.advanceTimersByTime(SETTLED_MS)
    expect(preload).not.toHaveBeenCalled()
  })
})
