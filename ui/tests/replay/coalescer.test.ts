import { describe, expect, it, vi } from 'vitest'
import { createCoalescer } from '../../src/replay/coalescer'
import { stubFrames } from './fixtures'

describe('createCoalescer', () => {
  it('runs at most once per animation frame however many events arrive', () => {
    const frames = stubFrames()
    const apply = vi.fn()
    const coalescer = createCoalescer<number>(apply)
    Array.from({ length: 600 }, (_, event) => event).forEach(coalescer.push)
    expect(frames.waiting()).toBe(1)
    expect(apply).not.toHaveBeenCalled()
    frames.run()
    expect(apply).toHaveBeenCalledOnce()
    expect(apply.mock.calls[0][0]).toHaveLength(600)
    frames.run()
    expect(apply).toHaveBeenCalledOnce()
  })

  it('hands each event over once, in order, and asks for a new frame only when one arrives', () => {
    const frames = stubFrames()
    const apply = vi.fn()
    const coalescer = createCoalescer<string>(apply)
    coalescer.push('a')
    coalescer.push('b')
    frames.run()
    expect(frames.waiting()).toBe(0)
    coalescer.push('c')
    frames.run()
    expect(apply.mock.calls).toEqual([[['a', 'b']], [['c']]])
  })

  it('applies nothing once stopped, and ignores what arrives after', () => {
    const frames = stubFrames()
    const apply = vi.fn()
    const coalescer = createCoalescer<string>(apply)
    coalescer.push('a')
    coalescer.stop()
    coalescer.push('b')
    expect(frames.waiting()).toBe(0)
    frames.run()
    expect(apply).not.toHaveBeenCalled()
  })
})
