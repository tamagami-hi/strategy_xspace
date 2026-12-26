import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import type { Mark } from '../../../src/charts/fillMarks'
import type { Bar, Candle } from '../../../src/replay/charts/candles'
import type { Style } from '../../../src/replay/charts/layouts'
import { createPaneChart, priceText } from '../../../src/replay/charts/paneChart'
import { OTHER_THEME, THEME } from '../../charts/themes'
import { at } from '../fixtures'
import { type FakeSeries, PRICE_PANE_HEIGHT, chartOf, resetCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

function candle(second: number, close: number): Candle {
  return { start: at(second), open: close, high: close + 2, low: close - 2, close, seconds: 60 }
}

function bar(second: number, close: number | null): Bar {
  return { start: at(second), candle: close === null ? null : candle(second, close) }
}

function datum(second: number, close: number) {
  return { time: chartTime(at(second)), open: close, high: close + 2, low: close - 2, close }
}

function mark(second: number, side: Mark['side'], text = `${side} at ${second}`): Mark {
  return { ts: at(second), side, text }
}

const RIGHT_BARS = 6
const DAY_MINUTES = Array.from({ length: 30 }, (_, minute) => minute * 60)
const RSI = { title: 'RSI 14', slot: 5, pane: 1 as const, points: [{ ts: at(60), value: 55 }] }

function paneOf(style: Style) {
  const box = document.createElement('div')
  box.setAttribute('aria-label', 'the chart')
  const onPoint = vi.fn()
  return { pane: createPaneChart(box, style, THEME, onPoint), chart: chartOf('the chart'), onPoint }
}

function optionsOf(series: FakeSeries) {
  return Object.assign({}, series.options, ...series.applyOptions.mock.calls.map(([options]) => options as object)) as Record<string, unknown>
}

describe('a pane chart', () => {
  beforeEach(() => {
    resetCharts()
    document.documentElement.style.fontSize = '1rem'
  })

  afterEach(() => {
    document.documentElement.style.fontSize = ''
  })

  it.each(['candles', 'line'] as const)('draws no price line across a %s chart, in either theme, and keeps its last value on the axis', (style) => {
    const { pane, chart } = paneOf(style)
    expect(optionsOf(chart.series()).priceLineVisible).toBe(false)
    pane.setTheme(OTHER_THEME)
    const shown = optionsOf(chart.series())
    expect(shown.priceLineVisible).toBe(false)
    expect(shown.lastValueVisible).not.toBe(false)
  })

  it('draws candles on IST times, and goes to the latest only when it draws afresh', () => {
    const { pane, chart } = paneOf('candles')
    pane.drawBars([bar(0, 100), bar(60, 104)], true)
    expect(chart.series().kind).toBe('candles')
    expect(chart.data()).toEqual([datum(0, 100), datum(60, 104)])
    expect(chart.scale.scrollToRealTime).toHaveBeenCalledOnce()
    pane.drawBars([bar(60, 106), bar(120, 107)], false)
    expect(chart.data()).toEqual([datum(0, 100), datum(60, 106), datum(120, 107)])
    expect(chart.series().setData).toHaveBeenCalledOnce()
    expect(chart.scale.scrollToRealTime).toHaveBeenCalledOnce()
  })

  it('keeps the place of a bar with nothing known, on candles drawn afresh and appended', () => {
    const { pane, chart } = paneOf('candles')
    pane.drawBars([bar(0, 100), bar(60, null), bar(120, 104)], true)
    pane.drawBars([bar(180, null), bar(240, 105)], false)
    expect(chart.data()).toEqual([
      datum(0, 100),
      { time: chartTime(at(60)) },
      datum(120, 104),
      { time: chartTime(at(180)) },
      datum(240, 105),
    ])
  })

  it('draws a line afresh without what it drew before', () => {
    const { pane, chart } = paneOf('line')
    pane.drawLine([{ ts: at(0), value: 100 }, { ts: at(1), value: 101 }], true)
    pane.drawLine([{ ts: at(0), value: 100 }], true)
    expect(chart.series().kind).toBe('line')
    expect(chart.data()).toEqual([{ time: chartTime(at(0)), value: 100 }])
  })

  it('breaks a line at an absent second, never at a zero, whether it is drawn afresh or appended', () => {
    const broken = [
      { time: chartTime(at(0)), value: 100, color: 'transparent' },
      { time: chartTime(at(1)) },
      { time: chartTime(at(2)), value: 0 },
    ]
    const points = [
      { ts: at(0), value: 100 },
      { ts: at(1), value: null },
      { ts: at(2), value: 0 },
    ]
    const whole = paneOf('line')
    whole.pane.drawLine(points, true)
    expect(whole.chart.data()).toEqual(broken)
    resetCharts()
    const grown = paneOf('line')
    grown.pane.drawLine(points.slice(0, 1), true)
    grown.pane.drawLine(points.slice(1, 2), false)
    grown.pane.drawLine(points.slice(2), false)
    expect(grown.chart.data()).toEqual(broken)
  })

  it('marks a fill on the bar that holds it, and moves the mark of one whose bar comes later', () => {
    const { pane, chart } = paneOf('candles')
    pane.drawBars([bar(0, 100)], true)
    pane.setMarks([mark(59, 'sell'), mark(75, 'buy')])
    expect(chart.marks().map(({ time, shape }) => [time, shape])).toEqual([
      [chartTime(at(0)), 'arrowDown'],
      [chartTime(at(0)), 'arrowUp'],
    ])
    pane.drawBars([bar(60, 101)], false)
    expect(chart.marks().map(({ time, shape }) => [time, shape])).toEqual([
      [chartTime(at(0)), 'arrowDown'],
      [chartTime(at(60)), 'arrowUp'],
    ])
  })

  it('marks a fill on the bar that holds it on a line of bars too', () => {
    const { pane, chart } = paneOf('line')
    pane.setWidth(60)
    pane.drawLine([{ ts: at(0), value: 100 }, { ts: at(60), value: 101 }], true)
    pane.setMarks([mark(59, 'sell')])
    expect(chart.marks().map(({ time }) => time)).toEqual([chartTime(at(0))])
  })

  it('marks a fill on a line of seconds at its own second', () => {
    const { pane, chart } = paneOf('line')
    pane.drawLine([{ ts: at(0), value: 100 }, { ts: at(1), value: 101 }, { ts: at(2), value: 102 }], true)
    pane.setMarks([mark(1, 'buy')])
    expect(chart.marks()).toEqual([{ time: chartTime(at(1)), position: 'belowBar', shape: 'arrowUp', color: THEME.gain }])
  })

  it('lists the fills of the nearest mark to the pointer, and none far from one', () => {
    const { pane, chart } = paneOf('line')
    pane.drawLine(Array.from({ length: 60 }, (_, second) => ({ ts: at(second), value: 100 })), true)
    pane.setMarks([mark(10, 'sell', 'first'), mark(10, 'buy', 'second'), mark(30, 'buy', 'third')])
    chart.scale.timeToCoordinate.mockImplementation((time) => (time - chartTime(at(0))) * 2)
    document.documentElement.style.fontSize = '10rem'
    expect(pane.fillsNear(22)).toEqual(['first', 'second'])
    expect(pane.fillsNear(59)).toEqual(['third'])
    expect(pane.fillsNear(400)).toBeUndefined()
  })

  it("draws each average price once, in the loss when sold and the gain when bought, and drops the old ones", () => {
    const { pane, chart } = paneOf('candles')
    pane.setAverages([{ price: 101.7, title: 'leg 1 sold', sold: true }])
    expect(chart.lines()).toMatchObject([{ price: 101.7, title: 'leg 1 sold', color: THEME.loss }])
    pane.setAverages([{ price: 90, title: 'leg 2 bought', sold: false }])
    expect(chart.lines()).toMatchObject([{ price: 90, title: 'leg 2 bought', color: THEME.gain }])
    pane.setAverages([])
    expect(chart.lines()).toEqual([])
  })

  it("takes another theme's colours for its frame, its series and its marks, without drawing its data again", () => {
    const { pane, chart } = paneOf('candles')
    pane.drawBars([bar(0, 100)], true)
    pane.setMarks([mark(10, 'sell')])
    pane.setTheme(OTHER_THEME)
    expect(chart.applyOptions).toHaveBeenLastCalledWith(
      expect.objectContaining({ layout: expect.objectContaining({ textColor: OTHER_THEME.muted, fontFamily: OTHER_THEME.mono }) }),
    )
    expect(chart.series().applyOptions).toHaveBeenLastCalledWith(expect.objectContaining({ upColor: OTHER_THEME.gain, downColor: OTHER_THEME.loss }))
    expect(chart.marks()[0].color).toBe(OTHER_THEME.loss)
    expect(chart.series().setData).toHaveBeenCalledOnce()
    pane.setAverages([{ price: 101.7, title: 'leg 1 sold', sold: true }])
    expect(chart.lines()[0].color).toBe(OTHER_THEME.loss)
  })

  it('shows seconds on its time axis under a minute only', () => {
    const { pane, chart } = paneOf('candles')
    pane.setWidth(15)
    expect(chart.applyOptions).toHaveBeenLastCalledWith({ timeScale: { secondsVisible: true } })
    pane.setWidth(60)
    expect(chart.applyOptions).toHaveBeenLastCalledWith({ timeScale: { secondsVisible: false } })
  })

  it('says where the pointer is as the user moves it and as the chart redraws under it, and nothing once it leaves', () => {
    const { chart, onPoint } = paneOf('candles')
    chart.point({ point: { x: 40, y: 30 }, time: chartTime(at(60)), sourceEvent: {} })
    expect(onPoint).toHaveBeenLastCalledWith({ time: chartTime(at(60)), x: 40, y: 30 })
    chart.point({ point: { x: 40, y: 30 }, time: chartTime(at(120)) })
    expect(onPoint).toHaveBeenLastCalledWith({ time: chartTime(at(120)), x: 40, y: 30 })
    chart.point({ point: { x: 900, y: 30 }, sourceEvent: {} })
    expect(onPoint).toHaveBeenLastCalledWith(null)
    chart.point({})
    expect(onPoint).toHaveBeenLastCalledWith(null)
  })

  it("can fit a whole day of seconds across a small chart", () => {
    const { chart } = paneOf('line')
    const options = chart.options as { timeScale: { minBarSpacing: number } }
    expect(options.timeScale.minBarSpacing * 23_100).toBeLessThan(200)
  })

  it('goes to the latest bar while nothing is framed, and goes away', () => {
    const { pane, chart } = paneOf('candles')
    pane.latest()
    expect(chart.scale.scrollToRealTime).toHaveBeenCalledOnce()
    pane.remove()
    expect(chart.isShown()).toBe(false)
  })

  it("holds the day's frame as whitespace beside its bars, through bars appended and drawn afresh", () => {
    const { pane, chart } = paneOf('candles')
    const day = DAY_MINUTES.map((second) => chartTime(at(second)))
    pane.setFrame(DAY_MINUTES.map(at))
    pane.drawBars([bar(0, 100)], true)
    pane.drawBars([bar(60, 101)], false)
    expect(chart.times()).toEqual(day)
    expect(chart.data()).toEqual([datum(0, 100), datum(60, 101)])
    pane.drawBars([bar(0, 99)], true)
    expect(chart.times()).toEqual(day)
  })

  it('frames the whole day and fits the prices drawn, and lets a new bar move the chart only while it is not fitted', () => {
    const { pane, chart } = paneOf('candles')
    expect(chart.options).toMatchObject({ timeScale: { allowShiftVisibleRangeOnWhitespaceReplacement: true } })
    pane.setFrame(DAY_MINUTES.map(at))
    pane.drawBars([bar(0, 100)], true)
    chart.priceScale('right').applyOptions({ autoScale: false })
    pane.setFit(true)
    expect(chart.applyOptions).toHaveBeenLastCalledWith({ timeScale: { allowShiftVisibleRangeOnWhitespaceReplacement: false } })
    pane.whole()
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 0, to: DAY_MINUTES.length - 1 })
    expect(chart.autoScaled()).toBe(true)
    pane.setFit(false)
    expect(chart.applyOptions).toHaveBeenLastCalledWith({ timeScale: { allowShiftVisibleRangeOnWhitespaceReplacement: true } })
  })

  it('frames the whole day again at every change of its size while fitted, also when first fitted before it had a width, and not while it is not', () => {
    const { pane, chart } = paneOf('candles')
    pane.setFrame(DAY_MINUTES.map(at))
    pane.drawBars([bar(0, 100)], true)
    pane.setFit(true)
    pane.whole()
    chart.scale.setVisibleLogicalRange.mockClear()
    chart.sizeChanged()
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenCalledOnce()
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 0, to: DAY_MINUTES.length - 1 })
    chart.priceScale('right').applyOptions({ autoScale: false })
    chart.sizeChanged()
    expect(chart.autoScaled()).toBe(true)
    pane.setFit(false)
    chart.scale.setVisibleLogicalRange.mockClear()
    chart.sizeChanged()
    expect(chart.scale.setVisibleLogicalRange).not.toHaveBeenCalled()
  })

  it("fits the RSI pane's prices too once the chart is fitted", () => {
    const { pane, chart } = paneOf('candles')
    pane.drawIndicators([RSI], true)
    chart.priceScale('right', 1).applyOptions({ autoScale: false })
    pane.whole()
    expect(chart.autoScaled(1)).toBe(true)
  })

  it("goes to the replay's second on Latest, framing the bars so far from the first when the chart would show an empty past", () => {
    const { pane, chart } = paneOf('candles')
    pane.setFrame(DAY_MINUTES.map(at))
    pane.drawBars([bar(0, 100), bar(60, 101), bar(120, 102)], true)
    pane.whole()
    chart.scale.scrollToRealTime.mockClear()
    pane.latest()
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 0, to: 2 + RIGHT_BARS })
    expect(chart.scale.scrollToRealTime).not.toHaveBeenCalled()
    chart.scale.setVisibleLogicalRange({ from: 0, to: 4 })
    pane.latest()
    expect(chart.scale.scrollToRealTime).toHaveBeenCalledOnce()
  })

  it('takes no measure point below its price pane once the RSI has a pane there', () => {
    const { pane } = paneOf('candles')
    expect(pane.anchorAt(10, PRICE_PANE_HEIGHT + 20)).not.toBeNull()
    pane.drawIndicators([RSI], true)
    expect(pane.anchorAt(10, PRICE_PANE_HEIGHT - 20)).not.toBeNull()
    expect(pane.anchorAt(10, PRICE_PANE_HEIGHT + 20)).toBeNull()
  })

  it("draws the RSI's 30 and 70 lines in the theme's muted colour, and again in the other theme's", () => {
    const { pane, chart } = paneOf('candles')
    pane.drawIndicators([RSI], true)
    const rsi = chart.line('RSI 14')
    expect(rsi?.lines().map((line) => [line.price, line.color])).toEqual([
      [30, THEME.muted],
      [70, THEME.muted],
    ])
    pane.setTheme(OTHER_THEME)
    expect(rsi?.lines().map((line) => line.color)).toEqual([OTHER_THEME.muted, OTHER_THEME.muted])
  })

  it("keeps the RSI's scale to 0 to 100, with margins too small to label a value beyond them", () => {
    const { pane, chart } = paneOf('candles')
    pane.drawIndicators([RSI], true)
    const margins = chart.line('RSI 14')?.priceScale().applyOptions.mock.lastCall?.[0]?.scaleMargins
    expect(margins.top + margins.bottom).toBeLessThanOrEqual(0.1)
  })

  it("joins the strategy's marks to the fills' and tells what fired when pointed at", () => {
    const { pane, chart } = paneOf('line')
    pane.drawLine(Array.from({ length: 60 }, (_, second) => ({ ts: at(second), value: 100 })), true)
    pane.setMarks([mark(30, 'buy', 'bought')])
    const line = { key: 'exit:0:0:right', role: 'trailing_line', label: 'trailing line x', slot: 0, points: [{ ts: at(5), value: 99, live: true }] }
    const fired = { ts: at(10), value: 99.5, spent: false, text: 'Exit 1 fired at 10' }
    pane.setStrategy({ boxes: [], free: [], position: at(40), origin: at(0), width: 1, showBoxes: true, lines: [line], marks: [fired] })
    expect(chart.marks().map(({ time, shape }) => [time, shape])).toEqual([
      [chartTime(at(10)), 'circle'],
      [chartTime(at(30)), 'arrowUp'],
    ])
    expect(chart.line('trailing line x')?.data()).toEqual([{ time: chartTime(at(5)), value: 99, color: THEME.series[6 % THEME.series.length] }])
    chart.scale.timeToCoordinate.mockImplementation((time) => (time - chartTime(at(0))) * 2)
    document.documentElement.style.fontSize = '10rem'
    expect(pane.fillsNear(21)).toEqual(['Exit 1 fired at 10'])
  })

  it('keeps its prices from filling the pane while the day has drawn only a few flat bars', () => {
    const { pane, chart } = paneOf('candles')
    pane.setFloor(0.005)
    const options = chart.series().applyOptions.mock.lastCall?.[0] as { autoscaleInfoProvider: (original: () => unknown) => unknown }
    const narrow = { priceRange: { minValue: 24_956, maxValue: 24_992 } }
    expect(options.autoscaleInfoProvider(() => narrow)).toEqual({ priceRange: { minValue: 24_974 - 62.435, maxValue: 24_974 + 62.435 } })
    pane.setFloor(null)
    const none = chart.series().applyOptions.mock.lastCall?.[0] as typeof options
    expect(none.autoscaleInfoProvider(() => narrow)).toBe(narrow)
  })

  it('groups its prices the Indian way, with paise', () => {
    expect(priceText(2_500_000.5)).toBe('25,00,000.50')
    expect(priceText(101.7)).toBe('101.70')
  })

  it('attaches a drawing made from the chart itself and its price, and gives it back', () => {
    const { pane, chart } = paneOf('candles')
    const drawing = { drawn: true }
    const make = vi.fn(() => drawing)
    expect(pane.attach(make)).toBe(drawing)
    expect(make).toHaveBeenCalledExactlyOnceWith(chart, chart.series())
  })

  it('puts the pointer on a bar at a price, and takes it away again', () => {
    const { pane, chart } = paneOf('candles')
    pane.drawBars([bar(0, 100), bar(60, 104)], true)
    pane.pointAt({ start: at(60), price: 104 })
    expect(chart.setCrosshairPosition).toHaveBeenCalledExactlyOnceWith(104, chartTime(at(60)), chart.series())
    expect(chart.clearCrosshairPosition).not.toHaveBeenCalled()
    pane.pointAt(null)
    expect(chart.clearCrosshairPosition).toHaveBeenCalledOnce()
  })

  it('takes the pointer away where the chart has no scale to put it on, as when nothing of a line is in view, but not while another line has one', () => {
    const { pane, chart } = paneOf('candles')
    chart.series().priceToCoordinate.mockReturnValue(null as never)
    chart.added().forEach((each) => each.priceToCoordinate.mockReturnValue(null as never))
    pane.pointAt({ start: at(60), price: 104 })
    expect(chart.setCrosshairPosition).not.toHaveBeenCalled()
    expect(chart.clearCrosshairPosition).toHaveBeenCalledOnce()
    chart.added()[0].priceToCoordinate.mockReturnValue(50)
    pane.pointAt({ start: at(60), price: 104 })
    expect(chart.setCrosshairPosition).toHaveBeenCalledOnce()
  })
})
