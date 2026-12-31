import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { dayClock } from '../../../src/whatif/charts/dayClock'
import { NOTHING_HEARD, grownBy } from '../../../src/whatif/charts/forming'
import { drawingOf } from '../../../src/whatif/charts/picture'
import { type SeenHolder, createWhatIfPane } from '../../../src/whatif/charts/whatIfPane'
import { THEME } from '../../charts/themes'
import { chartOf, resetCharts } from '../../replay/lightweightCharts'
import { OPEN, answer, closeOf } from '../madePicture'
import { EXPIRY, chainOf, secondOf } from './heardChain'

vi.mock('lightweight-charts', async () => (await import('../../replay/lightweightCharts')).fakeCharts())

const NAME = 'spot'
const DAY = 375
const GRID = { first_ts: OPEN, last_ts: closeOf(DAY) }

function upTo(minutes: number, strike: number | null = null): DaySeries {
  const at = Array.from({ length: minutes }, (_, each) => each)
  return { ts: at.map((each) => closeOf(each + 1)), value: at.map((each) => 101 + each), strike: strike === null ? null : at.map(() => strike), step: 60 }
}

function paneOf(style: 'candles' | 'line' = 'candles', { minutes = 30, width = 60, seen = { current: null } as SeenHolder, of = 'spot' as 'spot' | 'atm_straddle', strike = null as number | null } = {}) {
  const box = document.createElement('div')
  box.setAttribute('aria-label', NAME)
  const pane = createWhatIfPane(box, style, THEME, seen, () => undefined)
  pane.setClock(dayClock(GRID, width))
  const draw = (reached: number, position = reached, own = strike) =>
    pane.drawReal({ key: 'spot', series: upTo(reached, own), position: closeOf(position), until: closeOf(position), step: 60 })
  draw(minutes)
  const day = { source: { kind: of }, date: '2026-08-12', expiry: EXPIRY, opens: OPEN, closes: closeOf(DAY) } as const
  const hear = (minute: number, second: number, index: number) => pane.drawNow(grownBy(chainOf(secondOf(minute, second), index), day))
  const chart = chartOf(NAME)
  const last = (count = 1) => chart.data().slice(-count).map(({ time, open, high, low, close, value }) => [time, ...(value === undefined ? [open, high, low, close] : [value])])
  return { pane, chart, draw, hear, last, seen }
}

const start = (minute: number) => chartTime(closeOf(minute - 1))

describe('the price of now on a chart of What if', () => {
  beforeEach(() => {
    resetCharts()
    document.documentElement.style.fontSize = '16px'
  })

  afterEach(() => {
    document.documentElement.style.fontSize = ''
  })

  it('moves the last candle with every price, and nothing else: no reload, no drawing of the paths', () => {
    const { pane, chart, hear, last } = paneOf()
    pane.drawPaths({ drawing: drawingOf(answer(), { kind: 'spot' }), levels: [], closest: [] })
    const loads = chart.series().setData.mock.calls.length
    const paths = chart.series().requests.count
    const views = chart.scale.setVisibleLogicalRange.mock.calls.length
    hear(31, 2, 13_100)
    expect(last()).toEqual([[start(31), 131, 131, 131, 131]])
    hear(31, 3, 13_050)
    expect(last(2)).toEqual([[start(30), 130, 130, 130, 130], [start(31), 131, 131, 130.5, 130.5]])
    expect(chart.data()).toHaveLength(31)
    expect(chart.series().setData.mock.calls.length).toBe(loads)
    expect(chart.series().requests.count).toBe(paths)
    expect(chart.scale.setVisibleLogicalRange.mock.calls.length).toBe(views)
  })

  it('gives way to the candle of the finished minute, once, with no gap before it comes and no second one after', () => {
    const { hear, draw, last, chart } = paneOf()
    hear(31, 58, 13_100)
    hear(32, 1, 13_300)
    draw(30, 31)
    expect(last(3)).toEqual([[start(30), 130, 130, 130, 130], [start(31), 131, 131, 131, 131], [start(32), 133, 133, 133, 133]])
    hear(32, 2, 13_200)
    draw(31)
    const drawn = [[start(31), 131, 131, 131, 131], [start(32), 133, 133, 132, 132]]
    expect(last(2)).toEqual(drawn)
    draw(31)
    expect(last(2)).toEqual(drawn)
    expect(chart.data()).toHaveLength(32)
    draw(32)
    expect(last(2)).toEqual([[start(31), 131, 131, 131, 131], [start(32), 132, 132, 132, 132]])
    expect(chart.data()).toHaveLength(32)
  })

  it('goes when no price is fresh any more, and the chart stands at its last finished minute', () => {
    const { pane, chart, hear, last } = paneOf()
    hear(31, 58, 13_100)
    hear(32, 1, 13_300)
    pane.drawNow(() => NOTHING_HEARD)
    expect(last()).toEqual([[start(30), 130, 130, 130, 130]])
    expect(chart.data()).toHaveLength(30)
    pane.drawNow(() => NOTHING_HEARD)
    expect(chart.series().pop).toHaveBeenCalledOnce()
  })

  it('goes on with the finished minutes of a wider candle, and gives them back as they were', () => {
    const { pane, hear, draw, last } = paneOf('candles', { minutes: 32, width: 300 })
    expect(last()).toEqual([[start(31), 131, 132, 131, 132]])
    hear(33, 5, 12_900)
    hear(33, 6, 13_150)
    expect(last()).toEqual([[start(31), 131, 132, 129, 131.5]])
    pane.drawNow(() => NOTHING_HEARD)
    expect(last()).toEqual([[start(31), 131, 132, 131, 132]])
    hear(33, 7, 12_900)
    draw(33)
    expect(last(2)).toEqual([[start(26), 126, 130, 126, 130], [start(31), 131, 133, 131, 133]])
  })

  it('is the end of the line where the chart is a line', () => {
    const { hear, draw, last } = paneOf('line')
    hear(31, 5, 13_350)
    expect(last(2)).toEqual([[start(30), 130], [start(31), 133.5]])
    draw(31)
    expect(last(2)).toEqual([[start(30), 130], [start(31), 131]])
  })

  it('leaves the hours in view where they are, whether a hand or the page has chosen them', () => {
    const chosen = { from: closeOf(20), to: closeOf(60) }
    const held = paneOf('candles', { seen: { current: chosen } })
    const place = held.chart.scale.getVisibleLogicalRange()
    held.hear(31, 58, 13_100)
    held.hear(32, 1, 13_300)
    held.draw(31)
    expect(held.chart.scale.getVisibleLogicalRange()).toEqual(place)
    held.pane.drawNow(() => NOTHING_HEARD)
    expect(held.chart.scale.getVisibleLogicalRange()).toEqual(place)
    expect(held.seen.current).toEqual(chosen)
    resetCharts()
    const whole = paneOf()
    whole.hear(31, 58, 13_100)
    whole.pane.drawNow(() => NOTHING_HEARD)
    expect(whole.chart.scale.getVisibleLogicalRange()).toEqual({ from: 0, to: DAY - 1 })
  })

  it('stays when the bars change their width', () => {
    const { pane, hear, last } = paneOf()
    hear(31, 5, 13_350)
    pane.setClock(dayClock(GRID, 300))
    pane.drawReal({ key: 'spot', series: upTo(30), position: closeOf(30), until: closeOf(30), step: 60 })
    expect(last(2)).toEqual([[start(26), 126, 130, 126, 130], [start(31), 133.5, 133.5, 133.5, 133.5]])
  })

  it('is told with its second where no pointer stands, and under a pointer nothing is told anew', () => {
    const { pane, hear } = paneOf()
    const before = pane.told(closeOf(30))
    hear(31, 5, 13_350)
    hear(31, 7, 13_300)
    expect(pane.told(null)).toEqual({ when: '09:45:07', real: 'O 133.50  H 133.50  L 133.00  C 133.00', paths: '' })
    expect(pane.told(closeOf(30))).toEqual(before)
    expect(pane.told(closeOf(31)).real).toBe('')
    pane.drawNow(() => NOTHING_HEARD)
    expect(pane.told(null)).toMatchObject({ when: '09:45', real: 'O 130.00  H 130.00  L 130.00  C 130.00' })
  })

  it('of the straddle at the money keeps its strike inside the minute, and names it', () => {
    const { pane, hear, draw, last } = paneOf('candles', { of: 'atm_straddle', strike: 2_500_000 })
    hear(31, 58, 0)
    hear(32, 1, 0)
    expect(pane.told(null)).toMatchObject({ when: '09:46:01', real: 'O 160.00  H 160.00  L 160.00  C 160.00  strike 25,000' })
    draw(31, 31, 2_505_000)
    expect(last()).toEqual([[start(31), 131, 131, 131, 131]])
    hear(32, 2, 0)
    expect(last()).toEqual([[start(32), 163, 163, 163, 163]])
    expect(pane.told(null).real).toMatch(/ {2}strike 25,050$/)
  })

  it('never becomes the level at which the last finished minute closed, where the paths begin', () => {
    const { hear, draw, chart } = paneOf()
    const anchors = () => chart.added().flatMap((series) => series.data().flatMap(({ value }) => (value === undefined ? [] : [value])))
    hear(31, 5, 13_350)
    draw(30, 31)
    expect(anchors()).toEqual([130])
    draw(31)
    expect(anchors()).toEqual([131])
  })

  it('waits for the first finished minute of the day', () => {
    const { chart, hear } = paneOf('candles', { minutes: 0 })
    hear(1, 5, 13_350)
    expect(chart.data()).toEqual([])
  })
})
