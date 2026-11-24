import { describe, expect, it } from 'vitest'
import { calendarFigure } from '../../src/charts/CalendarHeatmap'
import { histogramFigure } from '../../src/charts/ReturnHistogram'
import { longestDrawdown } from '../../src/results/drawdown'
import { THEME } from '../charts/themes'
import { DAY } from './fixtures'

const day = (date: string, net: number | null, extra = {}) => ({ ...DAY, date, net_pnl_paise: net, ...extra })

describe('the calendar heatmap', () => {
  it('lays each day on its week and weekday, a gap blank and a flat day zero', () => {
    const figure = calendarFigure(
      [
        day('2026-10-19', 173486),
        day('2026-10-20', 0, { status: 'no_trade' }),
        day('2026-10-21', null, { status: 'no_data', first_entry_ts: null }),
        day('2026-10-26', -761896),
        day('2026-10-27', 0, { status: 'filtered', kept: false, removed_by: 'dte' }),
      ],
      THEME,
    )
    const [trace] = figure.data as { type: string; x: string[]; y: string[]; z: (number | null)[][]; text: string[][] }[]
    expect(trace.type).toBe('heatmap')
    expect(trace.x).toEqual(['2026-10-19', '2026-10-26'])
    expect(trace.y).toEqual(['mon', 'tue', 'wed', 'thu', 'fri'])
    expect(trace.z).toEqual([
      [173486, -761896],
      [0, 0],
      [null, null],
      [null, null],
      [null, null],
    ])
    expect(trace.text[0]).toEqual(['2026-10-19: ₹1,734.86', '2026-10-26: -₹7,618.96'])
    expect(trace.text[1][1]).toBe('2026-10-27: ₹0.00, removed by dte')
    expect(trace.text[2]).toEqual(['2026-10-21: no data', ''])
    const [unknown] = calendarFigure([day('2026-10-21', null)], THEME).data as { text: string[][] }[]
    expect(unknown.text[2]).toEqual(['2026-10-21: unknown'])
    const [lost] = calendarFigure([day('2026-10-21', null, { status: 'no_data' })], THEME).data as { text: string[][] }[]
    expect(lost.text[2]).toEqual(['2026-10-21: data lost'])
  })

  it('labels a few of its weeks, each short and level, and names the years once', () => {
    const weeks = Array.from({ length: 19 }, (_, at) =>
      day(new Date(Date.UTC(2026, 6, 20) + at * 7 * 86_400_000).toISOString().slice(0, 10), 100),
    )
    const { xaxis } = calendarFigure(weeks, THEME).layout as {
      xaxis: { type: string; tickvals: string[]; ticktext: string[]; tickangle: number; title: { text: string } }
    }
    expect(xaxis.type).toBe('category')
    expect(xaxis.tickvals).toEqual(['2026-07-20', '2026-08-17', '2026-09-14', '2026-10-12', '2026-11-09'])
    expect(xaxis.ticktext).toEqual(['20 Jul', '17 Aug', '14 Sep', '12 Oct', '9 Nov'])
    expect(xaxis.tickangle).toBe(0)
    expect(xaxis.title.text).toBe('Week of, 2026')
    const two = calendarFigure([day('2025-12-29', 1), day('2026-01-05', 1)], THEME).layout as typeof xaxis & { xaxis: typeof xaxis }
    expect(two.xaxis.ticktext).toEqual(['29 Dec', '5 Jan'])
    expect(two.xaxis.title.text).toBe('Week of, 2025 to 2026')
  })

  it('adds the weekend rows only when a day falls on one', () => {
    const [trace] = calendarFigure([day('2026-10-24', 100)], THEME).data as { y: string[]; x: string[] }[]
    expect(trace.y).toEqual(['mon', 'tue', 'wed', 'thu', 'fri', 'sat'])
    expect(trace.x).toEqual(['2026-10-19'])
  })
})

describe('the return histogram', () => {
  it('counts the known days, as a percentage of the capital', () => {
    const figure = histogramFigure([day('2026-10-19', 500), day('2026-10-20', -1000), day('2026-10-21', null)], 100000, THEME)
    expect(figure.data).toMatchObject([{ type: 'histogram', x: [0.5, -1] }])
    expect(figure.layout).toMatchObject({ xaxis: { title: { text: 'Daily return, % of capital' } } })
  })

  it('counts only the days the view kept, so the days its filters removed do not pile up at zero', () => {
    const removed = day('2026-10-20', 0, { status: 'filtered', kept: false, removed_by: 'dte' })
    const flat = day('2026-10-21', 0, { status: 'no_trade' })
    const figure = histogramFigure([day('2026-10-19', 500), removed, flat], null, THEME)
    expect(figure.data).toMatchObject([{ x: [5, 0] }])
  })

  it('counts in rupees when the run has no capital, and says the return needs it', () => {
    const figure = histogramFigure([day('2026-10-19', 12345)], null, THEME)
    expect(figure.data).toMatchObject([{ x: [123.45] }])
    expect(figure.layout).toMatchObject({ xaxis: { title: { text: 'Daily P&L, ₹ (a return needs capital)' } } })
  })
})

describe('the longest drawdown', () => {
  it('counts the longest stretch under the running peak, skipping a gap', () => {
    const days = [
      day('2026-10-19', 100),
      day('2026-10-20', -50),
      day('2026-10-21', null, { status: 'no_data', first_entry_ts: null }),
      day('2026-10-22', 10),
      day('2026-10-23', 500),
      day('2026-10-26', -10),
    ]
    expect(longestDrawdown(days)).toEqual({ days: 2, start: '2026-10-20', end: '2026-10-22', recovered: true })
  })

  it('counts one still open as not recovered, and none where the equity never fell', () => {
    expect(longestDrawdown([day('2026-10-19', -1), day('2026-10-20', 0)])).toEqual({
      days: 2,
      start: '2026-10-19',
      end: '2026-10-20',
      recovered: false,
    })
    expect(longestDrawdown([day('2026-10-19', 1)])).toBeNull()
  })

  it('is unknown when a session has no net, never a shorter one or none', () => {
    expect(longestDrawdown([day('2026-10-19', -1), day('2026-10-20', null), day('2026-10-21', -1)])).toBe('unknown')
    expect(longestDrawdown([day('2026-10-19', 1), day('2026-10-20', null)])).toBe('unknown')
    expect(longestDrawdown([day('2026-10-19', 1), day('2026-10-20', null, { status: 'axis_untrusted', kept: false })])).toBeNull()
  })
})
