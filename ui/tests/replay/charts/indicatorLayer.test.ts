import { describe, expect, it, vi } from 'vitest'
import type { IChartApi } from 'lightweight-charts'
import { chartTheme } from '../../../src/charts/chartTheme'
import { chartTime } from '../../../src/charts/chartTime'
import type { IndicatorLine } from '../../../src/replay/charts/indicatorLines'
import { createIndicatorLayer } from '../../../src/replay/charts/indicatorLayer'
import { type FakeChart, fakeCharts } from '../lightweightCharts'
import { OTHER_THEME, THEME } from '../../charts/themes'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const T0 = Date.UTC(2026, 10, 26, 3, 45)
const SECOND = 1_000

function ema(every: number, count: number): IndicatorLine {
  const points = Array.from({ length: count }, (_, at) => ({ ts: T0 + (at + 1) * every * SECOND, value: 100 + at }))
  return { title: 'EMA 9', slot: 1, pane: 0, points }
}

function lineOf(title: string, slot: number, pane: 0 | 1): IndicatorLine {
  return { title, slot, pane, points: [{ ts: T0 + SECOND, value: 100 }] }
}

function layer(theme = chartTheme()) {
  const chart = fakeCharts().createChart(document.createElement('div'), {}) as FakeChart
  chart.addSeries('candles')
  const drawn = createIndicatorLayer(chart as unknown as IChartApi, document.createElement('div'), theme)
  return { chart, drawn }
}

describe("a chart's indicator layer", () => {
  it('draws the whole line again when the points it is given do not carry on from the ones it sent', () => {
    const { chart, drawn } = layer()
    drawn.draw([ema(5, 72)], true)
    const finer = ema(1, 360)
    expect(() => drawn.draw([finer], false)).not.toThrow()
    expect(chart.line('EMA 9')?.data().map((datum) => datum.time)).toEqual(finer.points.map(({ ts }) => chartTime(ts)))
  })

  it("labels VWAP's value on the price axis in its colour, as the RSI pane's, and no other price line's", () => {
    const { chart, drawn } = layer()
    drawn.draw([ema(5, 3), lineOf('VWAP', 3, 0), lineOf('BB mid', 4, 0), lineOf('BB upper', 4, 0), lineOf('RSI 14', 5, 1)], true)
    const shown = (title: string) => chart.line(title)?.options.lastValueVisible
    expect(['VWAP', 'EMA 9', 'BB mid', 'BB upper', 'RSI 14'].map(shown)).toEqual([true, false, false, false, true])
    const series = chartTheme().series
    expect(chart.line('VWAP')?.options.color).toBe(series[3 % series.length])
    expect(chart.line('VWAP')?.options.title).toBe('VWAP')
  })

  it('sends only the bars from the last one it sent while the line grows', () => {
    const { chart, drawn } = layer()
    drawn.draw([ema(5, 10)], true)
    const series = chart.line('EMA 9')
    drawn.draw([ema(5, 12)], false)
    expect(series?.setData).toHaveBeenCalledTimes(1)
    expect(series?.update).toHaveBeenCalledTimes(3)
    expect(series?.data()).toHaveLength(12)
  })

  it("grades the ladder's EMAs in one hue, the 8-bar lightest and the 89-bar strongest, dotted, and draws the ladder line solid, wider and in its own colour, in either theme (UI-20)", () => {
    const { chart, drawn } = layer(THEME)
    const emas = [8, 13, 21, 34, 55, 89].map((length) => `Ladder EMA ${length}`)
    const titles = [...emas, 'Fibonacci ladder']
    drawn.draw(titles.map((title) => lineOf(title, 6, 0)), true)
    const option = (title: string, name: string) => chart.line(title)?.options[name]
    expect(titles.map((title) => option(title, 'lineStyle'))).toEqual([1, 1, 1, 1, 1, 1, 0])
    expect(['Ladder EMA 8', 'Fibonacci ladder'].map((title) => option(title, 'lineWidth'))).toEqual([1, 2])
    const graded = (theme: typeof THEME) => [...theme.sequential.slice(1), theme.series[6]]
    expect(titles.map((title) => option(title, 'color'))).toEqual(graded(THEME))
    drawn.setTheme(OTHER_THEME)
    titles.forEach((title, at) => expect(chart.line(title)?.applyOptions).toHaveBeenCalledWith({ color: graded(OTHER_THEME)[at] }))
    expect(new Set([THEME, OTHER_THEME].flatMap((theme) => [theme.sequential[6], theme.series[6]])).size).toBe(4)
  })
})
