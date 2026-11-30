import { describe, expect, it } from 'vitest'
import { lastAtOrBefore, walker } from '../../../src/replay/charts/sorted'

const ROWS = [{ ts: 10 }, { ts: 20 }, { ts: 20 }, { ts: 40 }]

describe('rows in time order', () => {
  it('finds the last row at or before a time, none before the first', () => {
    expect(lastAtOrBefore(ROWS, 5, (row) => row.ts)).toBeUndefined()
    expect(lastAtOrBefore(ROWS, 20, (row) => row.ts)).toBe(ROWS[2])
    expect(lastAtOrBefore(ROWS, 39, (row) => row.ts)).toBe(ROWS[2])
    expect(lastAtOrBefore(ROWS, 99, (row) => row.ts)).toBe(ROWS[3])
  })

  it('walks forward through rising times with the same answers', () => {
    const step = walker(ROWS, (row) => row.ts)
    expect([5, 10, 20, 39, 40, 99].map(step)).toEqual([undefined, ROWS[0], ROWS[2], ROWS[2], ROWS[3], ROWS[3]])
  })
})
