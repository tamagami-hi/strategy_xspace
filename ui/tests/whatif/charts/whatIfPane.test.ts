import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime, tsAt } from '../../../src/charts/chartTime'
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

function paneOf(style: 'candles' | 'line', { series = SERIES, step = 60, minute = 3, rest = 0, width = 60, seen = { current: null } as SeenHolder } = {}) {
  const box = document.createElement('div')
  box.setAttribute('aria-label', NAME)
  const pane = createWhatIfPane(box, style, THEME, seen, () => undefined)
  pane.setClock(dayClock({ first_ts: OPEN + step * 1_000, last_ts: closeOf(DAY) }, width))
  const day = { key: 'spot', series, position: closeOf(minute), until: closeOf(minute + rest), step }
  pane.drawReal(day)
  const chart = chartOf(NAME)
  return { pane, chart, day, colours: () => Object.assign({}, ...chart.series().applyOptions.mock.calls.map(([options]) => options as object)) as Record<string, unknown> }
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

  it('is candles alone, in a neutral colour, hollow up and filled down, so none is taken for the green or the red line', () => {
    const { pane, colours } = paneOf('candles')
    const neutral = ({ muted }: typeof THEME) => ({
      upColor: 'transparent',
      downColor: muted,
      borderVisible: true,
      borderUpColor: muted,
      borderDownColor: muted,
      wickUpColor: muted,
      wickDownColor: muted,
      priceLineColor: muted,
    })
    expect(colours()).toMatchObject(neutral(THEME))
    expect(strokes()).toEqual([])
    pane.setTheme(OTHER_THEME)
    expect(colours()).toMatchObject(neutral(OTHER_THEME))
  })

  it('stands on a plain ground, without a grid, in either theme', () => {
    const { pane, chart } = paneOf('candles')
    pane.setTheme(OTHER_THEME)
    const grids = chart.applyOptions.mock.calls.flatMap(([options]) => (options as { grid?: Partial<Record<'vertLines' | 'horzLines', { visible?: boolean }>> }).grid ?? [])
    const last = (lines: 'vertLines' | 'horzLines') => grids.findLast((grid) => grid[lines]?.visible !== undefined)?.[lines]?.visible
    expect([last('vertLines'), last('horzLines')]).toEqual([false, false])
  })

  it('keeps its candles where they are under two dots wide, filled, since nothing hollow can be seen there, and as before when a hand draws them wider', () => {
    const { chart, colours } = paneOf('candles')
    const bars = () => [colours().upColor, colours().downColor, colours().borderUpColor, colours().wickDownColor]
    const all = ['transparent', THEME.muted, THEME.muted, THEME.muted]
    expect(bars()).toEqual(all)
    chart.drawnAcross(700)
    expect(bars()).toEqual(Array(4).fill(THEME.muted))
    const told = chart.series().applyOptions.mock.calls.length
    chart.drawnAcross(690)
    expect(chart.series().applyOptions.mock.calls.length).toBe(told)
    chart.scale.setVisibleLogicalRange({ from: 60, to: 120 })
    chart.zoomTo(null)
    expect(bars()).toEqual(all)
  })

  it('goes on as candles to the end of the day where the whole real day is shown, and back to the replay when it is not', () => {
    const { pane, chart, day } = paneOf('candles', { rest: DAY - 3 })
    const label = () => chart.series().applyOptions.mock.calls.findLast(([options]) => 'lastValueVisible' in (options as object))?.[0]
    expect(chart.data()).toHaveLength(DAY)
    expect(strokes()).toEqual([])
    expect(pane.told(closeOf(9)).real).toBe('O 109.00  H 109.00  L 109.00  C 109.00')
    expect(pane.told(null)).toMatchObject({ when: '09:18', real: 'O 103.00  H 103.00  L 103.00  C 103.00' })
    expect(label()).toEqual({ lastValueVisible: false })
    pane.drawReal({ ...day, position: closeOf(4) })
    expect(chart.data()).toHaveLength(DAY)
    pane.drawReal({ ...day, until: closeOf(3) })
    expect(chart.data()).toHaveLength(3)
    expect(pane.told(closeOf(9)).real).toBe('')
    expect(label()).toEqual({ lastValueVisible: true })
  })

  it('has a dot in a neutral colour under each minute in which the strike of its straddle changed, and names the strike', () => {
    const strike = MINUTES.map((_, at) => (at < 2 ? 2_500_000 : at < 5 ? 2_505_000 : 2_510_000))
    const { pane, chart, day } = paneOf('candles', { series: { ...SERIES, strike } })
    const dots = () => {
      const drawn = chart.markers.setMarkers.mock.calls.map(([markers]) => markers as { shape: string }[])
      return drawn.findLast((markers) => markers.some(({ shape }) => shape === 'circle'))
    }
    const dot = (minute: number, { muted }: typeof THEME) => ({ time: chartTime(closeOf(minute - 1)), position: 'belowBar', shape: 'circle', size: 0.5, color: muted })
    expect(dots()).toEqual([dot(3, THEME)])
    pane.drawReal({ ...day, position: closeOf(7), until: closeOf(7) })
    expect(dots()).toEqual([dot(3, THEME), dot(6, THEME)])
    pane.setTheme(OTHER_THEME)
    expect(dots()).toEqual([dot(3, OTHER_THEME), dot(6, OTHER_THEME)])
    expect(pane.told(closeOf(2)).real).toMatch(/ {2}strike 25,000$/)
    expect(pane.told(closeOf(3)).real).toMatch(/ {2}strike 25,050$/)
  })

  it('has no dot where the chart has no strike', () => {
    const { chart } = paneOf('candles')
    expect(chart.markers.setMarkers.mock.calls.flatMap(([markers]) => markers as unknown[])).toEqual([])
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
