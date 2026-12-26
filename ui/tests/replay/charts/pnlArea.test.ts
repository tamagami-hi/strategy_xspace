import { describe, expect, it } from 'vitest'
import type { ChartTheme } from '../../../src/charts/chartTheme'
import type { PositionBox } from '../../../src/replay/charts/boxes'
import { NOTHING_DRAWN, advance } from '../../../src/replay/charts/candles'
import { type PnlLine, createPnlArea, pnlRuns } from '../../../src/replay/charts/pnlArea'
import { tinted } from '../../../src/replay/charts/positionBoxes'

const T = 1_000_000
const HEIGHT = 1_000
const BASE_Y = 500
const DARK = { loss: '#f83c5c', gain: '#1de38f' }
const LIGHT = { loss: '#b42318', gain: '#43957b' }

function theme(pair: { loss: string; gain: string }): ChartTheme {
  return { ...pair, lossTint: '#220000', text: '#ffffff', soft: '#cccccc', muted: '#888888', grid: '#222222', axis: '#333333', surface: '#000000', accent: '#3366ff', series: ['#111111'], sequential: [], closest: [], diverging: [], body: 'Inter', mono: 'IBM Plex Mono' }
}

const at = (second: number) => T + second * 1_000

const BOOK: PositionBox = {
  key: 'book:1',
  leg: null,
  short: false,
  qty: 1,
  entry: 0,
  from: at(1),
  to: at(5),
  open: true,
  stops: [],
  targets: [],
  best: [],
  exit: null,
  steps: 0,
  initialStop: null,
}

function line(values: (number | null)[]): PnlLine {
  return { seconds: values.map((_, second) => at(second)), values }
}

interface Filled {
  style: string
  alpha: number
  clip: number[]
  path: number[][]
}

const xOfSecond = (start: number): number | null => (start - T) / 100
const DAY = { from: T, to: T + 86_400_000, spacing: 10 }

function filledWith(chosen: ChartTheme, pnl: PnlLine | null, boxes: readonly PositionBox[], width = 1, shown = true, xAt = xOfSecond, inView: typeof DAY | null = DAY) {
  const area = createPnlArea({ xAt, inView: () => inView }, chosen)
  area.primitive.attached?.({ series: { priceToCoordinate: (price: number) => BASE_Y - price }, requestUpdate: () => undefined } as never)
  area.draw({ pnl, boxes, origin: T, width, shown })
  const filled: Filled[] = []
  let path: number[][] = []
  let rect: number[] = []
  let clip: number[] = []
  const context = {
    fillStyle: '',
    globalAlpha: 1,
    save: () => undefined,
    restore: () => undefined,
    beginPath: () => (path = []),
    rect: (...given: number[]) => (rect = given),
    clip: () => (clip = rect),
    moveTo: (x: number, y: number) => path.push([x, y]),
    lineTo: (x: number, y: number) => path.push([x, y]),
    closePath: () => undefined,
    fill() {
      filled.push({ style: this.fillStyle, alpha: this.globalAlpha, clip, path })
    },
  }
  const target = {
    useMediaCoordinateSpace: (paint: (scope: { context: typeof context; mediaSize: { width: number; height: number } }) => void) =>
      paint({ context, mediaSize: { width: 1_000, height: HEIGHT } }),
  }
  area.primitive.paneViews?.()[0].renderer()?.draw(target as never)
  return filled
}

describe("the P&L's area on Strategy MTM", () => {
  const MOVING = line([0, 0, 4_000, 9_000, 3_000, -2_000, -5_000])

  it('fills from the base to the P&L at each second, in the chart gain above the base and the chart loss below it, in both themes', () => {
    for (const pair of [DARK, LIGHT]) {
      const [gain, loss] = filledWith(theme(pair), MOVING, [BOOK])
      const outline = [[10, 500], [10, 500], [20, 460], [30, 410], [40, 470], [50, 520], [50, 500]]
      expect(gain).toEqual({ style: tinted(pair.gain, 0.16), alpha: 1, clip: [0, 0, 1_000, BASE_Y], path: outline })
      expect(loss).toEqual({ style: tinted(pair.loss, 0.16), alpha: 1, clip: [0, BASE_Y, 1_000, HEIGHT - BASE_Y], path: outline })
    }
  })

  it('falls with the P&L after its best, and reads no second after the box ends', () => {
    const [gain] = filledWith(theme(DARK), MOVING, [{ ...BOOK, to: at(4) }])
    expect(gain.path.slice(1, -1)).toEqual([[10, 500], [20, 460], [30, 410], [40, 470]])
  })

  it("measures from the box's own base, and is faint once the book closes", () => {
    const [gain] = filledWith(theme(DARK), MOVING, [{ ...BOOK, entry: -100, open: false }])
    expect(gain.clip).toEqual([0, 0, 1_000, BASE_Y + 100])
    expect(gain.path[0]).toEqual([10, BASE_Y + 100])
    expect(gain.alpha).toBe(0.45)
  })

  it('breaks where the P&L is unknown or a second is missing, and joins nothing over the gap', () => {
    const pnl = line([0, 1_000, null, 2_000, 3_000])
    expect(pnlRuns(pnl, T, 1, at(0), at(4)).map((run) => run.map(({ start, value }) => [start, value]))).toEqual([
      [[at(0), 0], [at(1), 10]],
      [[at(3), 20], [at(4), 30]],
    ])
    const missing: PnlLine = { seconds: [at(0), at(1), at(4)], values: [0, 1_000, 2_000] }
    expect(pnlRuns(missing, T, 1, at(0), at(4))).toHaveLength(2)
  })

  it("reads each wider bar at its last known second, as the bar's close does", () => {
    const pnl = line([0, 1_000, 2_000, 3_000, 4_000, 5_000, 6_000, null, 8_000])
    const runs = pnlRuns(pnl, T, 5, at(1), at(7))
    expect(runs).toEqual([[{ start: at(0), value: 50 }, { start: at(5), value: 60 }]])
  })

  it('draws at most one point a pixel however many seconds the pixel holds, and always the newest second', () => {
    const seconds = 1_000
    const rising = line(Array.from({ length: seconds }, (_, second) => second * 10))
    const [gain] = filledWith(theme(DARK), rising, [{ ...BOOK, from: at(0), to: at(seconds - 1) }], 1, true, (start) => (start - T) / 10_000, { ...DAY, spacing: 0.1 })
    const edge = gain.path.slice(1, -1)
    expect(edge).toHaveLength(101)
    expect(edge[1]).toEqual([expect.closeTo(0.9, 6), expect.closeTo(BASE_Y - 0.9, 6)])
    expect(edge.at(-1)).toEqual([expect.closeTo(99.9, 6), expect.closeTo(BASE_Y - 99.9, 6)])
  })

  it('walks only the bars in view and one on each side, however long the day', () => {
    const seconds = Array.from({ length: 22_500 }, (_, second) => at(second))
    let read = 0
    const counted = new Proxy(seconds.map(() => 1_000), {
      get(held, key, own) {
        read += typeof key === 'string' && /^\d+$/.test(key) ? 1 : 0
        return Reflect.get(held, key, own) as unknown
      },
    })
    const box = { ...BOOK, from: at(0), to: at(22_499) }
    const [gain] = filledWith(theme(DARK), { seconds, values: counted }, [box], 1, true, xOfSecond, { from: at(20_000), to: at(20_010), spacing: 10 })
    expect(gain.path).toHaveLength(2 + 14)
    expect(gain.path[1][0]).toBe(199_990)
    expect(read).toBeLessThan(20)
    expect(filledWith(theme(DARK), MOVING, [BOOK], 1, true, xOfSecond, null)).toEqual([])
  })

  it('closes a wide bar in view at its own last second, not at the last second in view', () => {
    const pnl = line(Array.from({ length: 21 }, (_, second) => second * 100))
    const [gain] = filledWith(theme(DARK), pnl, [{ ...BOOK, from: at(1), to: at(20) }], 5, true, xOfSecond, { from: at(5), to: at(5), spacing: 50 })
    expect(gain.path.slice(1, -1)).toEqual([[0, 495], [50, 490], [100, 485]])
  })

  it('keeps the bars the chart knows when the book is a bar ahead of it, or its first bar is not there yet', () => {
    const ahead = (start: number) => (start > at(4) ? null : xOfSecond(start))
    const [gain] = filledWith(theme(DARK), MOVING, [BOOK], 1, true, ahead)
    expect(gain.path.slice(1, -1)).toEqual([[10, 500], [20, 460], [30, 410], [40, 470]])
    const behind = (start: number) => (start < at(2) ? null : xOfSecond(start))
    const [late] = filledWith(theme(DARK), MOVING, [BOOK], 1, true, behind)
    expect(late.path.slice(1, -1)).toEqual([[20, 460], [30, 410], [40, 470], [50, 520]])
  })

  it("shows each bar where the pane's own candle closes, and none where the pane draws none, whatever is unknown in it", () => {
    const values = Array.from({ length: 60 }, (_, second) => (second % 7 === 4 || (second >= 25 && second < 41) || second === 50 ? null : second * 100))
    const pnl = line(values)
    const series = { ts: pnl.seconds, value: values.map((paise) => (paise === null ? null : paise / 100)), strike: null }
    for (const width of [1, 5, 15]) {
      const candles = advance(series, width, T, NOTHING_DRAWN, at(59)).changed.map(({ start, close }) => ({ start, value: close }))
      const from = at(width === 1 ? 0 : 1)
      expect(pnlRuns(pnl, T, width, from, at(59)).flat()).toEqual(candles)
    }
  })

  it('shows a book one bar old as a sliver, and nothing with no box, no line or the boxes turned off', () => {
    const [gain] = filledWith(theme(DARK), line([0, 4_000]), [{ ...BOOK, to: at(1) }])
    expect(gain.path).toEqual([[10, 500], [10, 460], [11, 460], [11, 500]])
    expect(filledWith(theme(DARK), MOVING, [])).toEqual([])
    expect(filledWith(theme(DARK), null, [BOOK])).toEqual([])
    expect(filledWith(theme(DARK), MOVING, [BOOK], 1, false)).toEqual([])
  })
})
