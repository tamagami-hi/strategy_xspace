import { describe, expect, it, vi } from 'vitest'
import type { IChartApi } from 'lightweight-charts'
import type { ChartTheme } from '../../../src/charts/chartTheme'
import { chartTime } from '../../../src/charts/chartTime'
import type { ConditionLine } from '../../../src/replay/charts/conditionLines'
import { conditionMarkers, createConditionLayer, lineColour, rungColour } from '../../../src/replay/charts/conditionLayer'
import { type FakeChart, fakeCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const T = Date.UTC(2026, 9, 26, 3, 50)
const SERIES = ['#000001', '#000002', '#000003', '#000004', '#000005', '#000006', '#000007', '#000008']

function theme(muted: string, accent: string): ChartTheme {
  return { text: '#fff', soft: '#ccc', muted, grid: '#222', axis: '#333', surface: '#000', accent, gain: '#0f0', loss: '#f00', lossTint: '#200', series: SERIES, sequential: [], closest: [], diverging: [], body: 'Inter', mono: 'Mono' }
}

const TRAILING: ConditionLine = {
  key: 'exit:0:0:right',
  role: 'trailing_line',
  label: 'trailing line 1.02 * ema(straddle("atm"), 3)',
  slot: 0,
  points: [
    { ts: T, value: null, live: false },
    { ts: T + 1_000, value: 203.218, live: true },
    { ts: T + 2_000, value: 223.3954, live: false },
  ],
}

function layer(chosen: ChartTheme) {
  const chart = fakeCharts().createChart(document.createElement('div'), {}) as FakeChart
  chart.addSeries('line')
  return { chart, drawn: createConditionLayer(chart as unknown as IChartApi, chosen) }
}

describe("a chart's condition lines", () => {
  it('titles the trailing line by its role and text, labels its last value on the axis, and mutes it where not live', () => {
    const dark = theme('#777777', '#3366ff')
    const { chart, drawn } = layer(dark)
    drawn.draw([TRAILING])
    const line = chart.line(TRAILING.label)
    expect(line?.options).toMatchObject({ lastValueVisible: true, priceLineVisible: false })
    expect(line?.data()).toEqual([
      { time: chartTime(T) },
      { time: chartTime(T + 1_000), value: 203.218, color: lineColour(dark, 0) },
      { time: chartTime(T + 2_000), value: 223.3954, color: '#777777' },
    ])
  })

  it('redraws in the other theme and leaves a line that is no longer drawn', () => {
    const { chart, drawn } = layer(theme('#777777', '#3366ff'))
    drawn.draw([TRAILING])
    drawn.setTheme(theme('#aaaaaa', '#0044cc'))
    expect(chart.line(TRAILING.label)?.data().at(-1)).toMatchObject({ color: '#aaaaaa' })
    drawn.draw([])
    expect(chart.line(TRAILING.label)).toBeUndefined()
  })

  it('appends the seconds played to a line, and draws it again whole only after a seek back', () => {
    const dark = theme('#777777', '#3366ff')
    const { chart, drawn } = layer(dark)
    drawn.draw([{ ...TRAILING, points: TRAILING.points.slice(0, 2) }])
    const series = chart.line(TRAILING.label)
    const [setData, update] = [series!.setData, series!.update]
    expect(setData).toHaveBeenCalledTimes(1)
    drawn.draw([TRAILING])
    expect(setData).toHaveBeenCalledTimes(1)
    expect(update).toHaveBeenCalledTimes(2)
    expect(series?.data()).toEqual([
      { time: chartTime(T) },
      { time: chartTime(T + 1_000), value: 203.218, color: lineColour(dark, 0) },
      { time: chartTime(T + 2_000), value: 223.3954, color: '#777777' },
    ])
    drawn.draw([{ ...TRAILING, points: TRAILING.points.slice(0, 1) }])
    expect(setData).toHaveBeenCalledTimes(2)
    expect(series?.data()).toEqual([{ time: chartTime(T) }])
  })

  it('colours a line by its place among all the lines of its chart, so it keeps its colour while others are off', () => {
    const dark = theme('#777777', '#3366ff')
    const { chart, drawn } = layer(dark)
    drawn.draw([{ ...TRAILING, slot: 2 }])
    expect(chart.line(TRAILING.label)?.data()[1]).toMatchObject({ color: lineColour(dark, 2) })
    const light = theme('#aaaaaa', '#0044cc')
    drawn.setTheme(light)
    expect(chart.line(TRAILING.label)?.data()[1]).toMatchObject({ color: lineColour(light, 2) })
    expect(chart.line(TRAILING.label)?.applyOptions).toHaveBeenLastCalledWith({ color: lineColour(light, 2) })
  })

  it('marks what fired with a circle in the accent, a spent edge muted', () => {
    const markers = conditionMarkers(
      [
        { ts: T + 1_000, value: 216.2, spent: false, text: 'Exit 1 fired' },
        { ts: T + 2_000, value: 99, spent: true, text: 'not taken' },
      ],
      theme('#777777', '#3366ff'),
    )
    expect(markers).toEqual([
      { time: chartTime(T + 1_000), position: 'atPriceMiddle', price: 216.2, shape: 'circle', color: '#3366ff' },
      { time: chartTime(T + 2_000), position: 'atPriceMiddle', price: 99, shape: 'circle', color: '#777777' },
    ])
  })

  it("draws a ladder's rungs muted with their lengths on the axis, and the trailing line in its rung's colour", () => {
    const dark = theme('#777777', '#3366ff')
    const { chart, drawn } = layer(dark)
    const rung: ConditionLine = { key: 'exit:0:0:right:rung:0', role: 'rung', label: '55 min', slot: 1, points: [{ ts: T + 1_000, value: 210, live: false }] }
    const stepped: ConditionLine = {
      ...TRAILING,
      points: [
        { ts: T + 1_000, value: 203.2, live: true, rung: 1 },
        { ts: T + 2_000, value: 210, live: true, rung: 0 },
      ],
    }
    drawn.draw([stepped, rung])
    expect(chart.line('55 min')?.options).toMatchObject({ lastValueVisible: true, lineWidth: 1 })
    expect(chart.line('55 min')?.data()).toEqual([{ time: chartTime(T + 1_000), value: 210, color: '#777777' }])
    expect(chart.line(TRAILING.label)?.data().map((datum) => datum.color)).toEqual([rungColour(dark, 1), rungColour(dark, 0)])
  })
})
