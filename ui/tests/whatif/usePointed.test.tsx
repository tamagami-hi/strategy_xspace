import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { pointer } from '../../src/whatif/pointer'
import { usePointed, usePointing } from '../../src/whatif/usePointed'
import { MINUTE, THREE } from './timeAnswers'

function told() {
  const seen: (number | null)[] = []
  const view = renderHook(() => {
    const minute = usePointed()
    seen.push(minute)
    return minute
  })
  return { seen, view }
}

function wait(ms: number) {
  act(() => vi.advanceTimersByTime(ms))
}

describe('the minute last pointed at', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('is told at most once every 334 ms, and then the newest', () => {
    const { seen } = told()
    pointer.put(THREE)
    wait(0)
    for (let at = 1; at <= 5; at += 1) {
      pointer.put(THREE + at * MINUTE)
      wait(60)
    }
    expect(seen).toEqual([null, THREE])
    wait(34)
    expect(seen).toEqual([null, THREE, THREE + 5 * MINUTE])
  })

  it('stays when the pointer leaves the chart', () => {
    const { view } = told()
    pointer.put(THREE)
    wait(0)
    pointer.put(null)
    wait(1000)
    expect(view.result.current).toBe(THREE)
  })

  it('is still known to a tab opened later', () => {
    const first = told()
    pointer.put(THREE)
    wait(0)
    pointer.put(null)
    first.view.unmount()
    expect(told().view.result.current).toBe(THREE)
  })

  it('stops with the tab', () => {
    const { view } = told()
    pointer.put(THREE)
    view.unmount()
    wait(1000)
    expect(told().view.result.current).toBeNull()
  })
})

describe('the minute that is pointed at', () => {
  beforeEach(() => void vi.useFakeTimers())
  afterEach(() => void vi.useRealTimers())

  it('is none again once the pointer has left the chart', () => {
    const { result } = renderHook(usePointing)
    pointer.put(THREE)
    wait(0)
    expect(result.current).toBe(THREE)
    pointer.put(null)
    wait(334)
    expect(result.current).toBeNull()
  })
})
