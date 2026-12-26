import { describe, expect, it } from 'vitest'
import type { ChartTheme } from '../../../src/charts/chartTheme'
import type { PositionBox } from '../../../src/replay/charts/boxes'
import { createPositionBoxes, tinted } from '../../../src/replay/charts/positionBoxes'

const T = 1_000_000
const DARK = { loss: '#f83c5c', gain: '#1de38f' }
const LIGHT = { loss: '#b42318', gain: '#43957b' }

function theme(pair: { loss: string; gain: string }): ChartTheme {
  return { ...pair, lossTint: '#220000', text: '#ffffff', soft: '#cccccc', muted: '#888888', grid: '#222222', axis: '#333333', surface: '#000000', accent: '#3366ff', series: ['#111111'], sequential: [], closest: [], diverging: [], body: 'Inter', mono: 'IBM Plex Mono' }
}

const BOX: PositionBox = {
  key: 'leg:0:1',
  leg: 0,
  short: true,
  qty: 65,
  entry: 101.4,
  from: T,
  to: T + 4_000,
  open: true,
  stops: [
    { from: T, to: T + 2_000, price: 131.4 },
    { from: T + 2_000, to: T + 4_000, price: 126.4 },
  ],
  targets: [{ from: T, to: T + 4_000, price: 81.4 }],
  best: [],
  exit: null,
  steps: 1,
  initialStop: 131.4,
}

interface Drawn {
  fills: { style: string; alpha: number; rect: number[] }[]
  texts: string[]
  lines: { style: string; from: number[]; to: number[] }[]
}

const xOfSecond = (ts: number) => (ts - T) / 100

function drawnWith(chosen: ChartTheme, boxes: readonly PositionBox[], shown = true, xOf = xOfSecond) {
  const layer = createPositionBoxes({ xOf }, chosen)
  let requests = 0
  layer.primitive.attached?.({ series: { priceToCoordinate: (price: number) => 500 - price }, requestUpdate: () => (requests += 1) } as never)
  layer.setShown(shown)
  layer.draw(boxes, T + 4_000)
  const drawn: Drawn = { fills: [], texts: [], lines: [] }
  let from: number[] = []
  const context = {
    fillStyle: '',
    strokeStyle: '',
    globalAlpha: 1,
    lineWidth: 1,
    font: '',
    textBaseline: '',
    fillRect(...rect: number[]) {
      drawn.fills.push({ style: this.fillStyle, alpha: this.globalAlpha, rect })
    },
    fillText(text: string) {
      drawn.texts.push(text)
    },
    measureText: (text: string) => ({ width: text.length }),
    setLineDash: () => undefined,
    beginPath: () => undefined,
    moveTo: (...given: number[]) => (from = given),
    lineTo(...to: number[]) {
      drawn.lines.push({ style: this.strokeStyle, from, to })
    },
    stroke: () => undefined,
  }
  const target = {
    useMediaCoordinateSpace: (paint: (scope: { context: typeof context; mediaSize: { width: number } }) => void) =>
      paint({ context, mediaSize: { width: 1_000 } }),
  }
  const renderer = layer.primitive.paneViews?.()[0].renderer()
  renderer?.draw(target as never)
  return { layer, drawn, requests }
}

const BOOK: PositionBox = {
  ...BOX,
  key: 'book:1',
  leg: null,
  short: false,
  qty: 1,
  entry: 0,
  stops: [{ from: T, to: T + 4_000, price: -100 }],
  targets: [],
  best: [
    { from: T + 1_000, to: T + 3_000, price: 40 },
    { from: T + 3_000, to: T + 4_000, price: 90 },
  ],
  steps: 0,
  initialStop: -100,
}

describe('the position boxes', () => {
  it("fills the book's best so far in the chart gain, from the base up to each high, and keeps it in the autoscale", () => {
    const { drawn, layer } = drawnWith(theme(DARK), [BOOK])
    const gains = drawn.fills.filter((fill) => fill.style === tinted(DARK.gain, 0.16))
    expect(gains.map((fill) => fill.rect)).toEqual([
      [10, 500 - 40, 20, 40],
      [30, 500 - 90, 10, 90],
    ])
    expect(layer.primitive.autoscaleInfo?.(0 as never, 0 as never)?.priceRange).toEqual({ minValue: -100, maxValue: 90 })
  })

  it("fills each wider bar's best so far once, however many highs the bar made", () => {
    const highs = [
      { from: T + 1_000, to: T + 1_100, price: 40 },
      { from: T + 1_100, to: T + 1_200, price: 50 },
      { from: T + 1_200, to: T + 2_000, price: 60 },
      { from: T + 2_000, to: T + 2_100, price: 70 },
      { from: T + 2_100, to: T + 2_100, price: 80 },
    ]
    const { drawn } = drawnWith(theme(DARK), [{ ...BOOK, best: highs }], true, (ts) => Math.floor((ts - T) / 1_000) * 10)
    const gains = drawn.fills.filter((fill) => fill.style === tinted(DARK.gain, 0.16))
    expect(gains.map((fill) => fill.rect)).toEqual([
      [10, 500 - 60, 10, 60],
      [20, 500 - 80, 1, 80],
    ])
  })

  it('fills no pixel twice where bars are narrower than one, and leaves none of the way unfilled', () => {
    const highs = Array.from({ length: 100 }, (_, second) => ({ from: T + second * 1_000, to: T + (second + 1) * 1_000, price: second + 1 }))
    const { drawn } = drawnWith(theme(DARK), [{ ...BOOK, best: highs }], true, (ts) => (ts - T) / 4_000)
    const gains = drawn.fills.filter((fill) => fill.style === tinted(DARK.gain, 0.16)).map((fill) => fill.rect)
    expect(gains).toHaveLength(25)
    expect(gains.map(([left, , wide]) => [left, wide])).toEqual(gains.map((_, pixel) => [pixel, 1]))
    expect(gains.at(-1)?.[3]).toBe(100)
  })

  it("keeps the loss off the book's profit side once its stop locks a profit, its line still drawn", () => {
    const stops = [
      { from: T, to: T + 2_000, price: -100 },
      { from: T + 2_000, to: T + 4_000, price: 30 },
    ]
    const { drawn, layer } = drawnWith(theme(DARK), [{ ...BOOK, stops }])
    const losses = drawn.fills.filter((fill) => fill.style === tinted(DARK.loss, 0.16))
    expect(losses.map((fill) => fill.rect)).toEqual([[0, 500, 20, 100]])
    expect(drawn.lines).toContainEqual({ style: DARK.loss, from: [20, 470], to: [40, 470] })
    expect(layer.primitive.priceAxisViews?.().map((view) => view.text())).toEqual(['30.00'])
    expect(drawn.texts).toEqual(['no risk left: the stop keeps ₹30.00 of MTM'])
    const leg = drawnWith(theme(DARK), [{ ...BOX, stops: [{ from: T, to: T + 4_000, price: 95.2 }] }])
    expect(leg.drawn.texts).toEqual(['no risk left: the stop keeps ₹6.20 a unit'])
  })

  it('tints the stop zone with the chart loss and the target zone with the chart gain in both themes', () => {
    for (const pair of [DARK, LIGHT]) {
      const { drawn } = drawnWith(theme(pair), [BOX])
      const styles = [...new Set(drawn.fills.map((fill) => fill.style))]
      expect(styles).toEqual([tinted(pair.loss, 0.16), tinted(pair.gain, 0.16)])
    }
    expect(tinted('#f83c5c', 0.16)).toBe('rgba(248, 60, 92, 0.16)')
    expect(tinted('rgb(1, 2, 3)', 0.5)).toBe('rgba(1, 2, 3, 0.5)')
  })

  it('steps the stop zone at the second the engine moved it and labels an open box with its R:R now', () => {
    const { drawn } = drawnWith(theme(DARK), [BOX])
    const stops = drawn.fills.filter((fill) => fill.style === tinted(DARK.loss, 0.16))
    expect(stops.map((fill) => fill.rect)).toEqual([
      [0, 500 - 131.4, 20, 30],
      [20, 500 - 126.4, 20, 25],
    ].map(([x, y, w, h]) => [x, expect.closeTo(y, 6), w, expect.closeTo(h, 6)]))
    expect(drawn.texts).toEqual(['R:R 0.80'])
  })

  it('draws a closed box fainter, with no label, and labels the open stop and target on the price axis', () => {
    const closed = { ...BOX, open: false, exit: { ts: T + 4_000, decision: T + 3_000, reason: 'trail' } }
    const { drawn, layer } = drawnWith(theme(DARK), [closed])
    expect(new Set(drawn.fills.map((fill) => fill.alpha))).toEqual(new Set([0.45]))
    expect(drawn.texts).toEqual([])
    expect(layer.primitive.priceAxisViews?.()).toEqual([])
    const open = drawnWith(theme(DARK), [BOX]).layer
    expect(open.primitive.priceAxisViews?.().map((view) => view.text())).toEqual(['126.40', '81.40'])
  })

  it('keeps every drawn level in the autoscale, and leaves the chart and its scale when turned off', () => {
    const { layer, requests } = drawnWith(theme(DARK), [BOX])
    expect(layer.primitive.autoscaleInfo?.(0 as never, 0 as never)).toEqual({ priceRange: { minValue: 81.4, maxValue: 131.4 } })
    expect(requests).toBeGreaterThan(0)
    const hidden = drawnWith(theme(DARK), [BOX], false)
    expect(hidden.drawn.fills).toEqual([])
    expect(hidden.layer.primitive.autoscaleInfo?.(0 as never, 0 as never)).toBeNull()
    expect(hidden.layer.primitive.priceAxisViews?.().every((view) => view.visible?.() === false)).toBe(true)
  })

  it('finds the box under the pointer, and none outside it or while turned off', () => {
    const { layer } = drawnWith(theme(DARK), [BOX])
    expect(layer.at(10, 500 - 100)?.key).toBe('leg:0:1')
    expect(layer.at(10, 500 - 150)).toBeNull()
    expect(layer.at(90, 500 - 100)).toBeNull()
    expect(drawnWith(theme(DARK), [BOX], false).layer.at(10, 500 - 100)).toBeNull()
  })
})
