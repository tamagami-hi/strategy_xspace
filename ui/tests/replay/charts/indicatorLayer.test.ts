import { describe, expect, it, vi } from 'vitest'
import type { IChartApi } from 'lightweight-charts'
import { chartTheme } from '../../../src/charts/chartTheme'
import { chartTime } from '../../../src/charts/chartTime'
import type { IndicatorLine } from '../../../src/replay/charts/indicatorLines'
import { createIndicatorLayer } from '../../../src/replay/charts/indicatorLayer'
import { type FakeChart, fakeCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const T0 = Date.UTC(2026, 10, 26, 3, 45)
const SECOND = 1_000

function ema(every: number, count: number): IndicatorLine {
  const points = Array.from({ length: count }, (_, at) => ({ ts: T0 + (at + 1) * every * SECOND, value: 100 + at }))
  return { title: 'EMA 9', slot: 1, pane: 0, points }
}

function layer() {
  const chart = fakeCharts().createChart(document.createElement('div'), {}) as FakeChart
  chart.addSeries('candles')
  const drawn = createIndicatorLayer(chart as unknown as IChartApi, document.createElement('div'), chartTheme())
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

  it('sends only the bars from the last one it sent while the line grows', () => {
    const { chart, drawn } = layer()
    drawn.draw([ema(5, 10)], true)
    const series = chart.line('EMA 9')
    drawn.draw([ema(5, 12)], false)
    expect(series?.setData).toHaveBeenCalledTimes(1)
    expect(series?.update).toHaveBeenCalledTimes(3)
    expect(series?.data()).toHaveLength(12)
  })
})
