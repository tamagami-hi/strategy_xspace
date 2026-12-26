import { describe, expect, it, vi } from 'vitest'
import { forgetKept } from '../../src/pages/shell/kept'
import { pointer } from '../../src/whatif/pointer'

const AT_TEN = Date.UTC(2021, 1, 1, 4, 30)
const SECOND = 1000

describe('the one pointer of the page', () => {
  it('tells every listener the minute by its end, once for all the seconds of it', () => {
    const one = vi.fn()
    const other = vi.fn()
    pointer.watch(one)
    pointer.watch(other)
    pointer.put(AT_TEN + 12 * SECOND)
    pointer.put(AT_TEN + 48 * SECOND)
    pointer.put(AT_TEN + 60 * SECOND)
    pointer.put(AT_TEN + 61 * SECOND)
    expect(one.mock.calls).toEqual([[AT_TEN + 60 * SECOND], [AT_TEN + 120 * SECOND]])
    expect(other.mock.calls).toEqual(one.mock.calls)
  })

  it('tells that it left, and tells a listener that comes later where it stands', () => {
    pointer.put(AT_TEN)
    const late = vi.fn()
    pointer.watch(late)
    expect(late.mock.calls).toEqual([[AT_TEN]])
    pointer.put(null)
    expect(late.mock.calls).toEqual([[AT_TEN], [null]])
  })

  it('tells nothing to one that has stopped listening', () => {
    const gone = vi.fn()
    const stop = pointer.watch(gone)
    stop()
    pointer.put(AT_TEN)
    expect(gone).not.toHaveBeenCalled()
  })

  it('is forgotten at sign-out', () => {
    pointer.put(AT_TEN)
    forgetKept()
    const next = vi.fn()
    pointer.watch(next)
    expect(next).not.toHaveBeenCalled()
  })
})
