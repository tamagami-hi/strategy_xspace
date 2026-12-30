import { describe, expect, it } from 'vitest'
import { PARTS } from '../../src/pages/whatif/parts'

const ORDER = ['Lines', 'Chain', 'Why', 'Time', 'Turns', 'Basis', 'Table', 'Dictionary']

describe('the tabs of the column', () => {
  it('stand once each, in the order of the plan, three of them with a longer name of their own', () => {
    const titles = PARTS.map(({ title }) => title)
    expect(titles).toEqual(ORDER)
    expect(new Set(PARTS.map(({ id }) => id)).size).toBe(PARTS.length)
    expect(PARTS.map(({ words }) => words)).toEqual([undefined, undefined, undefined, undefined, 'Days that turn', 'What it rests on', undefined, 'What the words mean'])
  })
})
