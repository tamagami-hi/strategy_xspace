import { describe, expect, it } from 'vitest'
import type { FillRow } from '../../src/api/types'
import { fillMarks } from '../../src/charts/EquityChart'

const FILL: FillRow = {
  fill_id: 1,
  ts: Date.parse('2026-10-19T09:20:01+05:30'),
  date: '2026-10-19',
  leg: 0,
  side: 'sell',
  quantity: 65,
  reason: 'entry',
}

describe("the equity chart's fills", () => {
  it('gives each fill its tooltip line: the date on a day curve, the date and second on a finer one', () => {
    expect(fillMarks([FILL], true, [{ date: '2026-10-19', kept: true }])).toEqual([
      { ts: Date.parse('2026-10-19T00:00:00+05:30'), side: 'sell', text: '2026-10-19 sell 65, leg 1, entry' },
    ])
    expect(fillMarks([FILL], false, undefined)).toEqual([
      { ts: FILL.ts, side: 'sell', text: '2026-10-19 09:20:01 sell 65, leg 1, entry' },
    ])
  })
})
