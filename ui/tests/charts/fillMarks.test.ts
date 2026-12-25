import { describe, expect, it } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import { type Mark, fillsAt, markersOf, placed, tipLines, toldApart, unseen } from '../../src/charts/fillMarks'
import { THEME } from './themes'

const AT = Date.UTC(2026, 9, 30, 4, 0)
const SECOND = 1000

function mark(ts: number, side: Mark['side'], text = `${side} at ${ts}`): Mark {
  return { ts, side, text }
}

describe('fill marks (UI-6)', () => {
  it('draws one marker per side at each chart time, however many fills share it', () => {
    const marks = [mark(AT, 'sell'), mark(AT, 'sell'), mark(AT, 'buy'), mark(AT, 'buy'), mark(AT + SECOND, 'buy')]
    const drawn = markersOf(placed(marks, [], false), THEME)
    expect(drawn.map(({ time, position, shape }) => [time, position, shape])).toEqual([
      [chartTime(AT), 'aboveBar', 'arrowDown'],
      [chartTime(AT), 'belowBar', 'arrowUp'],
      [chartTime(AT + SECOND), 'belowBar', 'arrowUp'],
    ])
  })

  it('writes no word on a marker and colours buys in the chart gain and sells in the chart loss', () => {
    const drawn = markersOf(placed([mark(AT, 'sell'), mark(AT, 'buy')], [], false), THEME)
    expect(drawn.every((marker) => marker.text === undefined)).toBe(true)
    expect(drawn.map((marker) => marker.color)).toEqual([THEME.loss, THEME.gain])
  })

  it("puts a fill on a line's first drawn point at or after it, and on a bar that holds it", () => {
    const drawn = [chartTime(AT), chartTime(AT + 60 * SECOND)]
    const fill = mark(AT + 20 * SECOND, 'buy')
    expect(placed([fill], drawn, false)[0].time).toBe(chartTime(AT + 60 * SECOND))
    expect(placed([fill], drawn, true)[0].time).toBe(chartTime(AT))
    const later = mark(AT + 90 * SECOND, 'sell')
    expect(placed([later], drawn, false)[0].time).toBe(chartTime(AT + 90 * SECOND))
    expect(placed([later], drawn, true)[0].time).toBe(chartTime(AT + 60 * SECOND))
  })

  it('lists every fill at a chart time, in order, for its tooltip', () => {
    const drawn = [chartTime(AT + 60 * SECOND)]
    const marks = [mark(AT, 'sell', 'first'), mark(AT + 30 * SECOND, 'buy', 'second'), mark(AT + 61 * SECOND, 'buy', 'third')]
    const found = fillsAt(placed(marks, drawn, false))
    expect(found.get(chartTime(AT + 60 * SECOND))).toEqual(['first', 'second'])
    expect(found.get(chartTime(AT + 61 * SECOND))).toEqual(['third'])
  })

  it('shows at most six fills, then says how many more', () => {
    const lines = Array.from({ length: 8 }, (_, at) => `fill ${at + 1}`)
    expect(tipLines(lines)).toEqual([...lines.slice(0, 6), 'and 2 more'])
    expect(tipLines(lines.slice(0, 6))).toEqual(lines.slice(0, 6))
    expect(tipLines(lines.slice(0, 7))).toEqual([...lines.slice(0, 6), 'and 1 more'])
  })
})

describe('how many arrows are drawn at once', () => {
  const minute = (at: number) => AT + at * 60 * SECOND
  const each = (count: number, side: Mark['side']) => Array.from({ length: count }, (_, at) => mark(minute(at), side))
  const arrows = (marks: Mark[]) => markersOf(placed(marks, [], false), THEME)
  const view = (from: number, to: number) => ({ from: chartTime(minute(from)), to: chartTime(minute(to)) })

  it('tells arrows apart while those in view have room beside one another, the ends of the view with them', () => {
    const drawn = arrows(each(10, 'buy'))
    expect(toldApart(drawn, view(0, 9), 10)).toBe(true)
    expect(toldApart(drawn, view(0, 9), 9)).toBe(false)
    expect(toldApart(drawn, view(3, 6), 4)).toBe(true)
    expect(toldApart(drawn, view(3, 6), 3)).toBe(false)
  })

  it('counts the buys and the sells apart, since one side is drawn below the line and the other above it', () => {
    const drawn = arrows([...each(6, 'buy'), ...each(4, 'sell')])
    expect(toldApart(drawn, view(0, 9), 6)).toBe(true)
    expect(toldApart(drawn, view(0, 9), 5)).toBe(false)
  })

  it('keeps one arrow of no size for each side drawn, so the price scale stays where the arrows put it', () => {
    const sides = (marks: Mark[]) => unseen(arrows(marks)).map(({ position, size }) => [position, size])
    expect(sides([...each(6, 'buy'), ...each(4, 'sell')])).toEqual([
      ['aboveBar', 0],
      ['belowBar', 0],
    ])
    expect(sides(each(6, 'buy'))).toEqual([['belowBar', 0]])
    expect(sides([])).toEqual([])
  })
})
