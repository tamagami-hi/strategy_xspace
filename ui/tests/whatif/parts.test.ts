import { describe, expect, it } from 'vitest'
import { PARTS } from '../../src/pages/whatif/parts'

describe('the tabs of the column', () => {
  it('hold Time, and Days that turn after it, each once', () => {
    const titles = PARTS.map(({ title }) => title)
    expect(titles.filter((title) => title === 'Time' || title === 'Days that turn')).toEqual(['Time', 'Days that turn'])
    expect(new Set(PARTS.map(({ id }) => id)).size).toBe(PARTS.length)
  })
})
