import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Bar, LineAt } from '../../../src/replay/charts/candles'
import { createPaneChart } from '../../../src/replay/charts/paneChart'
import { THEME } from '../../charts/themes'
import { at, stubFrames } from '../fixtures'
import { chartOf, resetCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const OPTION_WIDE = 99
const OPTION_NARROW = 80
const SPOT_WIDE = 107
const RSI = { title: 'RSI 14', slot: 5, pane: 1 as const, points: [{ ts: at(60), value: 55 }] }

function point(second: number, value: number): LineAt {
  return { ts: at(second), value }
}

function bar(second: number, close: number): Bar {
  return { start: at(second), candle: { start: at(second), open: close, high: close, low: close, close, seconds: 60 } }
}

function paneOf(style: 'candles' | 'line' = 'line') {
  const box = document.createElement('div')
  box.setAttribute('aria-label', 'the chart')
  return { pane: createPaneChart(box, style, THEME, vi.fn()), chart: chartOf('the chart') }
}

describe("a pane chart's price axis", () => {
  beforeEach(() => {
    resetCharts()
  })

  it('reads its width in the frame after a draw, once however many draws come before it', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.laidOutAxis(OPTION_NARROW)
    pane.drawLine([point(0, 1_002)], true)
    pane.drawLine([point(1, 1_003)], false)
    pane.drawLine([point(2, 1_004)], false)
    chart.laidOutAxis(OPTION_WIDE)
    expect(chart.minimumAxis()).toBe(0)
    expect(frames.waiting()).toBe(1)
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_WIDE)
  })

  it('keeps the widest it has drawn when a price loses a digit, and widens when one gains a digit', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.laidOutAxis(OPTION_WIDE)
    pane.drawLine([point(0, 1_002)], true)
    frames.run()
    chart.laidOutAxis(OPTION_NARROW)
    pane.drawLine([point(1, 998)], false)
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_WIDE)
    chart.laidOutAxis(SPOT_WIDE)
    pane.drawLine([point(2, 10_004)], false)
    frames.run()
    expect(chart.minimumAxis()).toBe(SPOT_WIDE)
  })

  it('keeps the widest its candles have drawn too', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf('candles')
    chart.laidOutAxis(OPTION_WIDE)
    pane.drawBars([bar(0, 1_002)], true)
    frames.run()
    chart.laidOutAxis(OPTION_NARROW)
    pane.drawBars([bar(60, 998)], false)
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_WIDE)
  })

  it('starts again from what a fresh draw shows, so a seek back shows nothing of the prices after it', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.laidOutAxis(SPOT_WIDE)
    pane.drawLine([point(0, 10_004)], true)
    frames.run()
    pane.drawLine([point(0, 998)], true)
    expect(chart.minimumAxis()).toBe(0)
    chart.laidOutAxis(OPTION_NARROW)
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_NARROW)
    chart.laidOutAxis(OPTION_NARROW - 4)
    pane.drawLine([point(1, 97)], false)
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_NARROW)
  })

  it('keeps the width an indicator, an average line or a zoom gave it', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.laidOutAxis(OPTION_NARROW)
    pane.drawIndicators([RSI], true)
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_NARROW)
    chart.laidOutAxis(OPTION_WIDE)
    pane.setAverages([{ price: 1_020.5, title: 'leg 1 bought', sold: false }])
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_WIDE)
    chart.laidOutAxis(SPOT_WIDE)
    chart.resize()
    frames.run()
    expect(chart.minimumAxis()).toBe(SPOT_WIDE)
  })

  it('asks for no frame and hears no size once it is gone', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    pane.drawLine([point(0, 1_002)], true)
    pane.remove()
    chart.resize()
    expect(frames.waiting()).toBe(0)
  })
})
