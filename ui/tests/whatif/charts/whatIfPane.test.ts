import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { tsAt } from '../../../src/charts/chartTime'
import type { DaySeries } from '../../../src/replay/charts/daySeries'
import { dayClock } from '../../../src/whatif/charts/dayClock'
import { type SeenHolder, createWhatIfPane } from '../../../src/whatif/charts/whatIfPane'
import { OTHER_THEME, THEME } from '../../charts/themes'
import { chartOf, resetCharts } from '../../replay/lightweightCharts'
import { type Stroke, recorder } from '../canvas'
import { MINUTE, OPEN, closeOf } from '../madePicture'

vi.mock('lightweight-charts', async () => (await import('../../replay/lightweightCharts')).fakeCharts())

const NAME = 'spot'
const DAY = 375
const HEIGHT = 30_000
const MINUTES = Array.from({ length: DAY }, (_, at) => closeOf(at + 1))
const SERIES: DaySeries = { ts: MINUTES, value: MINUTES.map((_, at) => 101 + at), strike: null, step: 60 }

function paneOf(style: 'candles' | 'line', { series = SERIES, step = 60, minute = 3, width = 60, seen = { current: null } as SeenHolder } = {}) {
  const box = document.createElement('div')
  box.setAttribute('aria-label', NAME)
  const pane = createWhatIfPane(box, style, THEME, seen, () => undefined)
  pane.setClock(dayClock({ first_ts: OPEN + step * 1_000, last_ts: closeOf(DAY) }, width))
  pane.drawReal({ key: 'spot', series, position: closeOf(minute), step })
  const chart = chartOf(NAME)
  return { pane, chart, colours: () => Object.assign({}, ...chart.series().applyOptions.mock.calls.map(([options]) => options as object)) as Record<string, unknown> }
}

function strokes(): Stroke[] {
  const chart = chartOf(NAME)
  chart.scale.timeToCoordinate.mockImplementation((time) => (tsAt(time) - OPEN) / MINUTE)
  const { painted, target } = recorder(() => undefined, { width: 900, height: HEIGHT })
  const views = chart.added().flatMap((series) => series.primitives().flatMap((primitive) => primitive.paneViews?.() ?? []))
  views.forEach((view) => (view.renderer() as { draw: (target: object) => void }).draw(target))
  return painted.filter((each): each is Stroke => each.kind === 'stroke')
}

describe('the market on a chart of What if', () => {
  beforeEach(() => {
    resetCharts()
    document.documentElement.style.fontSize = '16px'
  })

  afterEach(() => {
    document.documentElement.style.fontSize = ''
  })

  it('is candles in a neutral colour, hollow up and filled down, so none is taken for the green or the red line', () => {
    const { pane, colours } = paneOf('candles')
    const neutral = ({ surface, muted, series }: typeof THEME) => ({
      upColor: surface,
      downColor: muted,
      borderVisible: true,
      borderUpColor: muted,
      borderDownColor: muted,
      wickUpColor: muted,
      wickDownColor: muted,
      priceLineColor: series[0],
    })
    expect(colours()).toMatchObject(neutral(THEME))
    pane.setTheme(OTHER_THEME)
    expect(colours()).toMatchObject(neutral(OTHER_THEME))
  })

  it('has a line through the close of every minute, whatever the width of its bars, up to the replay', () => {
    paneOf('candles', { width: 300, minute: 7 })
    expect(strokes()).toEqual([expect.objectContaining({ colour: THEME.series[0], path: [1, 2, 3, 4, 5, 6, 7].map((minute) => [minute - 5, HEIGHT - 100 - minute]) })])
  })

  it('is that line alone where its candles would be under two dots wide, and candles again when a hand draws them wider', () => {
    const { chart, colours } = paneOf('candles')
    const bars = () => [colours().upColor, colours().downColor, colours().borderUpColor, colours().wickDownColor]
    const all = [THEME.surface, THEME.muted, THEME.muted, THEME.muted]
    expect(bars()).toEqual(all)
    chart.drawnAcross(700)
    expect(bars()).toEqual(Array(4).fill('transparent'))
    expect(colours().priceLineColor).toBe(THEME.series[0])
    expect(strokes()).toHaveLength(1)
    const told = chart.series().applyOptions.mock.calls.length
    chart.drawnAcross(690)
    expect(chart.series().applyOptions.mock.calls.length).toBe(told)
    chart.scale.setVisibleLogicalRange({ from: 60, to: 120 })
    chart.zoomTo(null)
    expect(bars()).toEqual(all)
  })

  it('is one line, not two, where the chart is a line', () => {
    const { colours } = paneOf('line')
    expect(colours()).toMatchObject({ color: THEME.series[0] })
    expect(colours()).not.toHaveProperty('upColor')
    expect(strokes()).toEqual([])
  })

  it('makes its minute candles of the seconds of a per-second day, from the open on', () => {
    const ts = Array.from({ length: 201 }, (_, at) => OPEN + at * 1_000)
    const { chart } = paneOf('candles', { series: { ts, value: ts.map((_, at) => at), strike: null, step: 1 }, step: 1, minute: 2 })
    expect(chart.data().map(({ open, high, low, close }) => [open, high, low, close])).toEqual([[1, 60, 1, 60], [61, 120, 61, 120]])
  })

  it('keeps the hours a hand has chosen when its bars change width, though the chart moves its view by itself on the way', () => {
    const seen = { current: { from: closeOf(60), to: closeOf(120) } }
    const { pane, chart } = paneOf('candles', { seen })
    chart.added().forEach((series) =>
      series.setData.mockImplementation(() => {
        chart.scale.setVisibleLogicalRange({ from: 0, to: 1 })
        chart.zoomTo(null)
      }),
    )
    pane.setClock(dayClock({ first_ts: closeOf(1), last_ts: closeOf(DAY) }, 300))
    expect(seen.current).toEqual({ from: closeOf(60), to: closeOf(120) })
  })
})
