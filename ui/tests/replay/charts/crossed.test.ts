import { describe, expect, it, vi } from 'vitest'
import { createCrossed } from '../../../src/replay/charts/crossed'

describe('the crosshair shared by the charts', () => {
  it('is heard by every chart but the one that says it, until one stops listening', () => {
    const crossed = createCrossed()
    const [first, second, third] = [vi.fn(), vi.fn(), vi.fn()]
    crossed.hear('1', first)
    const quiet = crossed.hear('2', second)
    crossed.hear('3', third)
    crossed.say('1', 42)
    expect(first).not.toHaveBeenCalled()
    expect(second).toHaveBeenCalledExactlyOnceWith(42)
    expect(third).toHaveBeenCalledExactlyOnceWith(42)
    quiet()
    crossed.say('1', null)
    expect(second).toHaveBeenCalledOnce()
    expect(third).toHaveBeenLastCalledWith(null)
  })
})
