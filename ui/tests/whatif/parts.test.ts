import { describe, expect, it } from 'vitest'
import { PARTS } from '../../src/pages/whatif/parts'

const ORDER = ['Lines', 'Chain', 'Why', 'Time', 'Turns', 'Basis']
const LONGEST = 5

describe('the tabs of the column', () => {
  it('stand once each, in the order of the plan, under names short enough for one row', () => {
    const titles = PARTS.map(({ title }) => title)
    expect(titles).toEqual(ORDER.filter((title) => titles.includes(title)))
    expect(titles).toEqual(expect.arrayContaining(['Lines', 'Time', 'Turns']))
    expect(new Set(PARTS.map(({ id }) => id)).size).toBe(PARTS.length)
    expect(Math.max(...titles.map((title) => title.length))).toBeLessThanOrEqual(LONGEST)
    expect(PARTS.find(({ title }) => title === 'Turns')?.words).toBe('Days that turn')
  })
})
