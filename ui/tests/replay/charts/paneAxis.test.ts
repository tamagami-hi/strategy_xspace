import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Bar, LineAt } from '../../../src/replay/charts/candles'
import { createPaneChart } from '../../../src/replay/charts/paneChart'
import { THEME } from '../../charts/themes'
import { at, stubFrames } from '../fixtures'
import { type FakeChart, chartOf, resetCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const OPTION_WIDE = 99
const OPTION_NARROW = 80
const SPOT_WIDE = 107
const SETTLED_WITHIN = 10
const RSI = { title: 'RSI 14', slot: 5, pane: 1 as const, points: [{ ts: at(60), value: 55 }] }

type Frames = ReturnType<typeof stubFrames>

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

function settle(frames: Frames) {
  Array.from({ length: SETTLED_WITHIN }).forEach(() => frames.run())
  expect(frames.waiting(), 'the chart and its axis stop asking for frames').toBe(0)
}

function raises(chart: FakeChart) {
  return chart.applyOptions.mock.calls.flatMap(([options]) => options.rightPriceScale?.minimumWidth ?? [])
}

describe("a pane chart's price axis", () => {
  beforeEach(() => {
    resetCharts()
  })

  it('reads its width once the chart has laid out the draws before it, in one frame of its own', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.labelsNeed(OPTION_WIDE)
    pane.drawLine([point(0, 1_002)], true)
    pane.drawLine([point(1, 1_003)], false)
    pane.drawLine([point(2, 1_004)], false)
    expect(chart.minimumAxis()).toBe(0)
    expect(frames.waiting()).toBe(2)
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_WIDE)
  })

  it('keeps the widest it has drawn when a price loses a digit, and widens when one gains a digit', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.labelsNeed(OPTION_WIDE)
    pane.drawLine([point(0, 1_002)], true)
    frames.run()
    chart.labelsNeed(OPTION_NARROW)
    pane.drawLine([point(1, 998)], false)
    settle(frames)
    expect(chart.axisWidth()).toBe(OPTION_WIDE)
    chart.labelsNeed(SPOT_WIDE)
    pane.drawLine([point(2, 10_004)], false)
    settle(frames)
    expect(chart.axisWidth()).toBe(SPOT_WIDE)
    expect(raises(chart)).toEqual([OPTION_WIDE, SPOT_WIDE])
  })

  it('keeps the widest its candles have drawn too', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf('candles')
    chart.labelsNeed(OPTION_WIDE)
    pane.drawBars([bar(0, 1_002)], true)
    frames.run()
    chart.labelsNeed(OPTION_NARROW)
    pane.drawBars([bar(60, 998)], false)
    settle(frames)
    expect(chart.axisWidth()).toBe(OPTION_WIDE)
  })

  it('starts again from what a fresh draw shows, so a seek back shows nothing of the prices after it', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.labelsNeed(SPOT_WIDE)
    pane.drawLine([point(0, 10_004)], true)
    settle(frames)
    chart.labelsNeed(OPTION_NARROW)
    pane.drawLine([point(0, 998)], true)
    expect(chart.minimumAxis()).toBe(0)
    settle(frames)
    expect(chart.axisWidth()).toBe(OPTION_NARROW)
    chart.labelsNeed(OPTION_NARROW - 4)
    pane.drawLine([point(1, 97)], false)
    settle(frames)
    expect(chart.axisWidth()).toBe(OPTION_NARROW)
  })

  it('reads nothing laid out before a seek back, though the chart widened by itself just before it', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.labelsNeed(OPTION_NARROW)
    pane.drawLine([point(0, 998)], true)
    frames.run()
    chart.labelsNeed(SPOT_WIDE)
    chart.laysOutAlone()
    frames.run()
    expect(chart.axisWidth()).toBe(SPOT_WIDE)
    expect(frames.waiting(), 'its widening asks to be held in the next frame').toBe(1)
    chart.labelsNeed(OPTION_NARROW - 4)
    pane.drawLine([point(0, 97)], true)
    settle(frames)
    expect(chart.axisWidth()).toBe(OPTION_NARROW - 4)
    expect(chart.minimumAxis()).toBe(OPTION_NARROW - 4)
  })

  it('keeps the width an indicator, an average line or a zoom gave it', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.labelsNeed(OPTION_NARROW)
    pane.drawIndicators([RSI], true)
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_NARROW)
    chart.labelsNeed(OPTION_WIDE)
    pane.setAverages([{ price: 1_020.5, title: 'leg 1 bought', sold: false }])
    frames.run()
    expect(chart.minimumAxis()).toBe(OPTION_WIDE)
    chart.labelsNeed(SPOT_WIDE)
    chart.laysOutAlone()
    settle(frames)
    expect(chart.minimumAxis()).toBe(SPOT_WIDE)
  })

  it('reads nothing once it is gone, though the chart lays out after it', () => {
    const frames = stubFrames()
    const { pane, chart } = paneOf()
    chart.labelsNeed(OPTION_WIDE)
    pane.drawLine([point(0, 1_002)], true)
    pane.remove()
    settle(frames)
    expect(chart.axisWidth()).toBe(OPTION_WIDE)
    expect(chart.priceScale).not.toHaveBeenCalled()
  })
})
