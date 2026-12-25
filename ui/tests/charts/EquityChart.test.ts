import { describe, expect, it } from 'vitest'
import type { EquityCurve, FillRow } from '../../src/api/types'
import { curveStop, drawnPart } from '../../src/charts/curve'
import { fillMarks, unmarkedText } from '../../src/charts/EquityChart'

const FILL: FillRow = {
  fill_id: 1,
  ts: Date.parse('2026-10-19T09:20:01+05:30'),
  date: '2026-10-19',
  leg: 0,
  side: 'sell',
  quantity: 65,
  reason: 'entry',
}
const NEXT: FillRow = { ...FILL, fill_id: 2, ts: Date.parse('2026-10-20T09:20:01+05:30'), date: '2026-10-20' }
const KEPT = [
  { date: '2026-10-19', kept: true },
  { date: '2026-10-20', kept: true },
]

function fine(points: [string, number | null][]): EquityCurve {
  return {
    view: 'base',
    resolution: 'downsampled',
    points: points.map(([when, value]) => ({
      ts: Date.parse(`${when}+05:30`),
      date: when.slice(0, 10),
      equity_paise: value,
    })),
  }
}

function daily(points: [string, number | null][]): EquityCurve {
  return { view: 'a1', resolution: 'day', points: points.map(([date, value]) => ({ date, equity_paise: value })) }
}

const WHOLE = fine([
  ['2026-10-19T09:15:00', 0],
  ['2026-10-20T15:29:59', 500],
])

describe("the equity chart's fills", () => {
  it('gives each fill its tooltip line: the date on a day curve, the date and second on a finer one', () => {
    expect(fillMarks([FILL], daily([['2026-10-19', 500]]), KEPT)).toEqual([
      { ts: Date.parse('2026-10-19T00:00:00+05:30'), side: 'sell', text: '2026-10-19 sell 65, leg 1, entry' },
    ])
    expect(fillMarks([FILL], WHOLE, KEPT)).toEqual([
      { ts: FILL.ts, side: 'sell', text: '2026-10-19 09:20:01 sell 65, leg 1, entry' },
    ])
  })

  it('names the orders brokerage counted on a fill, and a freeze quantity unknown', () => {
    const sliced: FillRow = { ...FILL, quantity: 1950, brokerage_orders: 2, freeze_qty: 1800 }
    const unknown: FillRow = { ...FILL, brokerage_orders: 1, freeze_qty: null }
    const texts = fillMarks([sliced], WHOLE, KEPT).concat(fillMarks([unknown], WHOLE, KEPT))
    expect(texts.map((mark) => mark.text)).toEqual([
      '2026-10-19 09:20:01 sell 1950, leg 1, entry, brokerage on 2 orders of at most 1800',
      '2026-10-19 09:20:01 sell 65, leg 1, entry, freeze quantity unknown',
    ])
  })

  it('marks only the fills of the days the view kept, on a fine curve as on a day one', () => {
    const removed = [KEPT[0], { date: '2026-10-20', kept: false }]
    expect(fillMarks([FILL, NEXT], WHOLE, removed).map((mark) => mark.ts)).toEqual([FILL.ts])
    expect(fillMarks([FILL, NEXT], WHOLE, undefined)).toEqual([])
  })

  it('marks none from where the curve stops', () => {
    const stopped = fine([
      ['2026-10-19T09:15:00', 0],
      ['2026-10-19T15:29:59', 500],
      ['2026-10-20T09:15:00', null],
      ['2026-10-20T15:29:59', null],
    ])
    expect(fillMarks([FILL, NEXT], stopped, KEPT).map((mark) => mark.ts)).toEqual([FILL.ts])
    const stoppedDaily = daily([
      ['2026-10-19', 500],
      ['2026-10-20', null],
    ])
    expect(fillMarks([FILL, NEXT], stoppedDaily, KEPT)).toHaveLength(1)
  })
})

describe('the fills of a held day counted with the next marked one (ENG-25)', () => {
  const LATER = [
    { date: '2026-10-19', kept: false },
    { date: '2026-10-20', kept: true },
  ]
  const ENTRY: FillRow = { ...FILL, counted_on: '2026-10-20' }
  const TEXT = '2026-10-19 09:20:01 sell 65, leg 1, entry, counted on 2026-10-20'
  const seconds = fine([
    ['2026-10-20T09:15:00', 100],
    ['2026-10-20T15:29:59', 500],
  ])

  it('are marked on the day that counts them, and say so', () => {
    expect(fillMarks([ENTRY, NEXT], seconds, LATER)).toEqual([
      { ts: Date.parse('2026-10-20T00:00:00+05:30'), side: 'sell', text: TEXT },
      { ts: NEXT.ts, side: 'sell', text: '2026-10-20 09:20:01 sell 65, leg 1, entry' },
    ])
    expect(fillMarks([ENTRY], daily([['2026-10-20', 500]]), LATER)).toEqual([
      { ts: Date.parse('2026-10-20T00:00:00+05:30'), side: 'sell', text: '2026-10-19 sell 65, leg 1, entry, counted on 2026-10-20' },
    ])
    expect(unmarkedText([ENTRY, NEXT], seconds, LATER)).toBeNull()
  })

  it('leave with the day that counts them, and with the curve when it stops there', () => {
    const removed = LATER.map((day) => ({ ...day, kept: false }))
    expect(fillMarks([ENTRY], seconds, removed)).toEqual([])
    const stopped = fine([
      ['2026-10-18T15:29:59', 100],
      ['2026-10-20T09:15:00', null],
    ])
    expect(fillMarks([ENTRY], stopped, LATER)).toEqual([])
    expect(unmarkedText([ENTRY], stopped, LATER)).toBe('Not marked: 1 fill after the curve stops')
    const stoppedDaily = daily([
      ['2026-10-18', 100],
      ['2026-10-20', null],
    ])
    expect(unmarkedText([ENTRY], stoppedDaily, LATER)).toBe('Not marked: 1 fill after the curve stops')
  })
})

describe('the fills that cannot be marked', () => {
  it('are counted by their cause', () => {
    const removed = [{ date: '2026-10-19', kept: false }, KEPT[1]]
    const stopped = fine([
      ['2026-10-18T15:29:59', 100],
      ['2026-10-20T09:15:00', null],
    ])
    expect(unmarkedText([FILL, FILL, NEXT], WHOLE, removed)).toBe('Not marked: 2 fills on days this view leaves out')
    expect(unmarkedText([FILL, FILL, NEXT], stopped, removed)).toBe(
      'Not marked: 2 fills on days this view leaves out and 1 fill after the curve stops',
    )
    expect(unmarkedText([FILL, NEXT], WHOLE, KEPT)).toBeNull()
  })

  it('are not counted before the days are read', () => {
    expect(unmarkedText([FILL], WHOLE, undefined)).toBeNull()
  })

  it('leave out no fill of a position the run left out, whose line says so', () => {
    const [mark] = fillMarks([{ ...FILL, left_out: true }], WHOLE, KEPT)
    expect(mark.text).toBe('2026-10-19 09:20:01 sell 65, leg 1, entry, left out of every figure')
  })
})

describe('where a curve stops', () => {
  it('is the first point after the last known one, and nowhere when the last point is known', () => {
    const stopped = daily([
      ['2026-10-19', 500],
      ['2026-10-20', null],
      ['2026-10-21', null],
    ])
    expect(curveStop(stopped.points)?.date).toBe('2026-10-20')
    expect(curveStop(daily([['2026-10-19', null]]).points)?.date).toBe('2026-10-19')
    expect(curveStop(WHOLE.points)).toBeNull()
    expect(curveStop([])).toBeNull()
  })

  it('is where its drawing ends, so the chart fits what is drawn and keeps no room for what is not', () => {
    const stopped = daily([
      ['2026-10-19', 500],
      ['2026-10-20', null],
      ['2026-10-21', 700],
      ['2026-10-22', null],
      ['2026-10-23', null],
    ])
    expect(drawnPart(stopped.points).map((point) => point.date)).toEqual(['2026-10-19', '2026-10-20', '2026-10-21'])
    expect(drawnPart(WHOLE.points)).toEqual(WHOLE.points)
    expect(drawnPart(daily([['2026-10-19', null]]).points)).toEqual([])
  })

  it('is not a gap the curve goes on after', () => {
    const gap = daily([
      ['2026-10-19', 500],
      ['2026-10-20', null],
      ['2026-10-21', 700],
    ])
    expect(curveStop(gap.points)).toBeNull()
  })
})
