import { describe, expect, it } from 'vitest'
import { logRows } from '../../src/replay/EventLog'
import { SECOND, T0, fill } from './fixtures'

describe('logRows', () => {
  it('puts the newest first, so what just happened shows without scrolling', () => {
    const rows = logRows(
      [fill(1)],
      [{ ts: T0 + 3 * SECOND, kind: 'stop', detail: 'stop hit' }],
      [{ from_ts: T0 + 2 * SECOND, to_ts: T0 + 2 * SECOND }],
    )
    expect(rows.map((row) => row.ts)).toEqual([3, 2, 1].map((seconds) => T0 + seconds * SECOND))
  })
})
