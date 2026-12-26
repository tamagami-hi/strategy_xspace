import type { IChartApi } from 'lightweight-charts'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ChartTheme } from '../../../src/charts/chartTheme'
import { tsAt } from '../../../src/charts/chartTime'
import type { ChartSource } from '../../../src/replay/charts/source'
import { type Shown, createCloud } from '../../../src/whatif/charts/cloud'
import { cloudPixels } from '../../../src/whatif/charts/cloudImage'
import { closestLines } from '../../../src/whatif/charts/closest'
import { dayClock } from '../../../src/whatif/charts/dayClock'
import type { PictureAnswer } from '../../../src/api/types/whatif'
import type { DrawnLevel } from '../../../src/whatif/charts/levels'
import { type Drawing, drawingOf } from '../../../src/whatif/charts/picture'
import { OTHER_THEME, THEME } from '../../charts/themes'
import { type Blit, type Painted, type Stroke, type Word, recorder, stubCanvas } from '../canvas'
import { MINUTE, OPEN, SPOT_ANSWER, answer, closeOf, lineOf, rankedAnswer, spotWith } from '../madePicture'

vi.mock('lightweight-charts', () => ({ LineSeries: 'line' }))

const SPOT: ChartSource = { kind: 'spot' }
const PUT: ChartSource = { kind: 'pe', strike: 2_500_000 }
const CLOCK = dayClock({ first_ts: OPEN + 1_000, last_ts: closeOf(5) }, 60)
const START_X = 20
const GRID = { counts: SPOT_ANSWER.grid.counts, paths: 8 }
const [, NORMAL, UPPER] = SPOT_ANSWER.lines
const START_SLOT = 2

interface Primitive {
  attached: (param: object) => void
  paneViews: () => { zOrder: () => string; renderer: () => { draw: (target: object) => void } }[]
  autoscaleInfo: (from: number, to: number) => { priceRange: { minValue: number; maxValue: number } } | null
}

const EMPTY: Shown = { drawing: null, real: null, levels: [], closest: [] }

function drawingIn(picture: PictureAnswer, source = SPOT): Drawing {
  const drawing = drawingOf(picture, source)
  if (drawing === null) {
    throw new Error('the picture has no such part')
  }
  return drawing
}

function drawn(picture: PictureAnswer, source = SPOT): Shown {
  return { ...EMPTY, drawing: drawingIn(picture, source) }
}

function cloudOn(theme: ChartTheme = THEME) {
  const canvas = stubCanvas()
  let primitive: Primitive | null = null
  let held: object[] = []
  const updates = { count: 0 }
  const anchored = { count: 0 }
  const placed = { timeToCoordinate: (time: number): number | null => ((tsAt(time) - OPEN) / MINUTE) * 10 }
  const chart = {
    timeScale: () => placed,
    addSeries: () => {
      const series = {
        setData: (data: object[]) => {
          held = data
          anchored.count += 1
        },
        priceToCoordinate: (price: number) => (110 - price) * 10,
        attachPrimitive: (next: Primitive) => {
          primitive = next
          next.attached({ series, chart, requestUpdate: () => (updates.count += 1) })
        },
      }
      return series
    },
  }
  const cloud = createCloud(chart as unknown as IChartApi, theme)
  cloud.setClock(CLOCK)
  const layer = (order: string, size?: { width: number; height: number }): Painted[] => {
    const { painted, target } = recorder(canvas.imageOf, size)
    primitive
      ?.paneViews()
      .filter((view) => view.zOrder() === order)
      .forEach((view) => view.renderer().draw(target))
    return painted
  }
  return { cloud, canvas, placed, updates, anchored, anchor: () => held, range: (from: number, to: number) => primitive?.autoscaleInfo(from, to), under: () => layer('bottom'), over: (size?: { width: number; height: number }) => layer('normal', size) }
}

function strokes(painted: Painted[]) {
  return painted.filter((each): each is Stroke => each.kind === 'stroke')
}

function images(painted: Painted[]) {
  return painted.filter((each): each is Blit => each.kind === 'image')
}

function words(painted: Painted[]) {
  return painted.filter((each): each is Word => each.kind === 'text')
}

function leftmost(each: Painted) {
  const xs = each.kind === 'stroke' ? each.path.flatMap((point) => (point === null ? [] : [point[0]])) : [each.kind === 'image' ? each.box[0] : each.at[0]]
  return Math.max(each.kind === 'text' ? 0 : each.from, Math.min(...xs))
}

describe('a cloud on a chart', () => {
  beforeEach(() => {
    document.documentElement.style.fontSize = '16px'
  })

  afterEach(() => {
    document.documentElement.style.fontSize = ''
    vi.restoreAllMocks()
  })

  it.each([
    ['light', THEME],
    ['dark', OTHER_THEME],
  ])('draws under the candles, in the %s theme: the counts, the first cloud, the trace, the edges, the middle and the minute', (_, theme) => {
    const { cloud, under } = cloudOn(theme)
    cloud.draw(drawn(answer()))
    const pixels = cloudPixels(GRID, theme.muted)
    const muted = { kind: 'stroke', colour: theme.muted, wide: 1, dash: [], alpha: 1, from: 0 }
    expect(under()).toEqual([
      { kind: 'image', from: START_X, box: [15, 60, 30, 80], image: { width: 3, height: 4, data: [...pixels.data] } },
      { ...muted, alpha: 0.5, path: [[0, 110], [10, 120], [20, 125], [30, 130], [40, 135]] },
      { ...muted, alpha: 0.5, path: [[0, 90], [10, 80], [20, 75], [30, 70], [40, 65]] },
      { ...muted, colour: theme.soft, path: [[10, 115], [20, 118]] },
      { ...muted, colour: theme.soft, path: [[10, 85], [20, 82]] },
      { ...muted, from: START_X, dash: [4, 3], path: [[20, 100], [30, 120], [40, 130]] },
      { ...muted, from: START_X, dash: [4, 3], path: [[20, 100], [30, 80], [40, 70]] },
      { ...muted, from: START_X, dash: [1, 3], path: [[20, 100], [30, 99], [40, 98]] },
      { ...muted, colour: theme.axis, path: [[20, 0], [20, 200]] },
    ])
  })

  it.each([
    ['light', THEME],
    ['dark', OTHER_THEME],
  ])('draws over the candles, in the %s theme: the three paths and their names at the right end', (_, theme) => {
    const { cloud, over } = cloudOn(theme)
    cloud.draw(drawn(answer()))
    const lower = { kind: 'stroke', colour: theme.loss, wide: 2, dash: [8, 4], alpha: 1 }
    const normal = { ...lower, colour: theme.text, dash: [] }
    const upper = { ...lower, colour: theme.gain, dash: [12, 4] }
    const text = { kind: 'text', colour: theme.text, base: 'middle' }
    expect(over()).toEqual([
      { ...lower, from: START_X, path: [[20, 100], [30, 119], [40, 128]] },
      { ...normal, from: START_X, path: [[20, 100], [30, 100], [40, 97]] },
      { ...upper, from: START_X, path: [[20, 100], [30, 81], [40, 69]] },
      { ...lower, from: 0, path: [[46, 128], [66, 128]] },
      { ...text, words: 'Lower extreme', at: [70, 128] },
      { ...normal, from: 0, path: [[46, 97], [66, 97]] },
      { ...text, words: 'Normal', at: [70, 97] },
      { ...upper, from: 0, path: [[46, 69], [66, 69]] },
      { ...text, words: 'Upper extreme', at: [70, 69] },
    ])
  })

  it('draws nothing left of its minute but the first cloud of the day and the trace', () => {
    const { cloud, under, over } = cloudOn()
    cloud.draw(drawn(answer()))
    const left = [...under(), ...over()].filter((each) => leftmost(each) < START_X)
    expect(left).toHaveLength(4)
    expect(left).toEqual(strokes(under()).slice(0, 4))
    expect(left.every((each) => each.kind === 'stroke' && each.dash.length === 0 && [THEME.muted, THEME.soft].includes(each.colour))).toBe(true)
  })

  it('tells its four lines apart by dash as well as by colour', () => {
    const { cloud, over } = cloudOn()
    cloud.draw(drawn(answer(), PUT))
    const lines = strokes(over()).slice(0, 4)
    expect(new Set(lines.map(({ colour }) => colour)).size).toBe(4)
    expect(new Set(lines.map(({ dash }) => dash.join(' '))).size).toBe(4)
    expect(words(over()).map((each) => each.words)).toEqual(['Lower extreme', 'Normal', 'Upper extreme', 'Added line'])
  })

  it('never mixes two pictures: the next one replaces the whole of the last, on the same chart and the same minutes', () => {
    const { cloud, under, over } = cloudOn()
    cloud.draw(drawn(answer()))
    const before = [...under(), ...over()]
    const next = spotWith(
      {
        edges: { lower: [10_100, 9_900], upper: [10_100, 10_400] },
        middle: [10_100, 10_110],
        lines: [lineOf('lower', 10_100, 9_910), lineOf('normal', 10_100, 10_120), lineOf('upper', 10_100, 10_390), null],
        grid: { from: 9_800, step: 300, counts: [[0, 8], [4, 4]], beyond: [[0, 0], [0, 0]] },
      },
      { version: 8, minute_ts: closeOf(4), minutes: 2, ago: { after_ms: 60 * MINUTE, from_ts: closeOf(4), lower: [9_700], upper: [10_300] } },
    )
    cloud.draw(drawn(next))
    const after = [...under(), ...over()]
    const alone = cloudOn()
    alone.cloud.draw(drawn(next))
    expect(after).toEqual([...alone.under(), ...alone.over()])
    expect(images(after)).toHaveLength(1)
    expect(images(after)[0].image).not.toEqual(images(before)[0].image)
    cloud.draw(EMPTY)
    expect([...under(), ...over()]).toEqual([])
  })

  it('makes its image once a picture, however often the chart is drawn, and again in the colours of another theme', () => {
    const { cloud, canvas, under } = cloudOn()
    cloud.draw(drawn(answer()))
    under()
    under()
    expect(canvas.made).toHaveLength(1)
    cloud.setTheme(OTHER_THEME)
    expect(images(under())[0].image.data).toEqual([...cloudPixels(GRID, OTHER_THEME.muted).data])
    expect(canvas.made).toHaveLength(2)
  })

  it('breaks a line where its level is unknown, and names a line that ends early where it ends', () => {
    const { cloud, under, over } = cloudOn()
    const lines = [lineOf('lower', 10_000, 9_810, null), NORMAL, UPPER]
    cloud.draw(drawn(spotWith({ middle: [10_000, null, 10_020], lines })))
    expect(strokes(under()).find(({ dash }) => dash[0] === 1)?.path).toEqual([[20, 100], null, [40, 98]])
    expect(strokes(over())[0].path).toEqual([[20, 100], [30, 119]])
    expect(words(over())[0]).toMatchObject({ words: 'Lower extreme, trading halts', at: [60, 119] })
  })

  it('shortens the names all together to what fits right of the lines, and never lets one out of the chart', () => {
    const { cloud, over } = cloudOn()
    cloud.draw(drawn(answer()))
    const at = (width: number) => ({ told: words(over({ width, height: 200 })).map((each) => [each.words, each.at[0]]), samples: strokes(over({ width, height: 200 })).length - 3 })
    expect(at(148)).toEqual({ told: [['Lower extreme', 70], ['Normal', 70], ['Upper extreme', 70]], samples: 3 })
    expect(at(147)).toEqual({ told: [['Lower', 70], ['Normal', 70], ['Upper', 70]], samples: 3 })
    expect(at(105)).toEqual({ told: [['Lower', 46], ['Normal', 46], ['Upper', 46]], samples: 0 })
    expect(at(70)).toEqual({ told: [['Lower', 40], ['Normal', 34], ['Upper', 40]], samples: 0 })
  })

  it('names a line where it leaves the view, when its end is not in it', () => {
    const { cloud, over } = cloudOn()
    cloud.draw(drawn(answer()))
    expect(words(over({ width: 35, height: 200 })).map(({ at }) => at[1])).toEqual([119, 100, 81])
    expect(words(over({ width: 15, height: 200 }))).toEqual([])
  })

  it('draws the rest of the real day over the paths, thicker than any of them and named, with or without a picture', () => {
    const { cloud, over, range } = cloudOn()
    const real = { minutes: [3, 4, 5].map(closeOf), levels: [100, 104, 105] }
    cloud.draw({ ...drawn(answer()), real })
    const line = strokes(over()).find(({ path: points }) => points.length === 3 && points.at(-1)?.[1] === 50)
    expect(line).toMatchObject({ colour: THEME.series[0], wide: 3, dash: [], path: [[20, 100], [30, 60], [40, 50]] })
    expect(words(over()).map((each) => each.words)).toEqual(['Lower extreme', 'Normal', 'Upper extreme', 'The real day'])
    expect(range(0, 10)?.priceRange.maxValue).toBe(105)
    cloud.draw({ ...EMPTY, real })
    expect(strokes(over())[0].path).toEqual([[20, 100], [30, 60], [40, 50]])
    expect(words(over()).map((each) => each.words)).toEqual(['The real day'])
  })

  it("draws the market's own line through its closes so far, in the colour the rest of the real day goes on in, under the paths", () => {
    const { cloud, over } = cloudOn()
    cloud.setMarket({ minutes: [1, 2].map(closeOf), levels: [98, 100] })
    expect(strokes(over())).toEqual([{ kind: 'stroke', colour: THEME.series[0], wide: 1.5, dash: [], alpha: 1, from: 0, path: [[0, 120], [10, 100]] }])
    cloud.draw(drawn(answer()))
    expect(strokes(over())[0].colour).toBe(THEME.series[0])
    expect(words(over()).map((each) => each.words)).toEqual(['Lower extreme', 'Normal', 'Upper extreme'])
    cloud.setMarket(null)
    expect(strokes(over())[0].colour).toBe(THEME.loss)
  })

  it('writes the words of a level near the top away from the reading that stands there', () => {
    const { cloud, over } = cloudOn()
    const across = (words: string, level: number): DrawnLevel => ({ words, look: 'pivot', minutes: [closeOf(1), closeOf(5)], levels: [level, level], across: true })
    cloud.draw({ ...EMPTY, levels: [across('R2', 107), across('R1', 105)] })
    expect(words(over()).map((each) => [each.words, each.at])).toEqual([['R2', [240, 30]], ['R1', [4, 50]]])
  })

  it('draws the named levels thin and apart by their dash, each with its words, and never stretches the scale for one', () => {
    const { cloud, over, range } = cloudOn()
    const across = (look: DrawnLevel['look'], level: number): DrawnLevel => ({ words: look, look, minutes: [closeOf(2), closeOf(5)], levels: [level, level], across: true })
    const still: DrawnLevel = { words: 'If nothing moves', look: 'still', minutes: [3, 4, 5].map(closeOf), levels: [100, 98.8, null], across: false }
    cloud.draw(drawn(answer()))
    const span = range(0, 10)
    cloud.draw({ ...drawn(answer()), levels: [across('peak', 109), across('pivot', 95), still, across('pivot', 20)] })
    expect(range(0, 10)).toEqual(span)
    const [peak, pivot, dashed] = strokes(over())
    expect([peak, pivot, dashed].map(({ wide, dash }) => [wide, dash])).toEqual([[1, []], [1, [2, 4]], [2, [2, 3]]])
    expect(peak.path).toEqual([[10, 10], [40, 10]])
    expect(dashed.path).toEqual([[20, 100], [30, 112]])
    const named = words(over())
    expect(named.filter(({ base }) => base === 'bottom').map((each) => [each.words, each.at])).toEqual([['peak', [240, 10]], ['pivot', [14, 150]]])
    expect(dashed.colour).toBe(THEME.soft)
  })

  it('calls the line of nothing moving Still, and takes that name away before it shortens or moves another', () => {
    const { cloud, over } = cloudOn()
    const still = (end: number): DrawnLevel => ({ words: 'If nothing moves', look: 'still', minutes: [3, 4, 5].map(closeOf), levels: [100, 100, end], across: false })
    const named = (width = 400) => words(over({ width, height: 200 })).map((each) => [each.words, each.at[1]])
    const others = [['Lower extreme', 128], ['Normal', 97], ['Upper extreme', 69]]
    cloud.draw({ ...drawn(answer()), levels: [still(98.6)] })
    expect(named()).toEqual([...others, ['Still', 114]])
    cloud.draw({ ...drawn(answer()), levels: [still(100.4)] })
    expect(named()).toEqual([...others, ['Still', 83]])
    expect(named(148)).toEqual([...others, ['Still', 83]])
    expect(named(147)).toEqual([['Lower', 128], ['Normal', 97], ['Upper', 69]])
    cloud.draw({ ...EMPTY, levels: [still(98.6)] })
    expect(named()).toEqual([['Still', 114]])
  })

  it('gives the line of nothing moving no name where every place near its end is taken', () => {
    const { cloud, over } = cloudOn()
    const picture = spotWith({ lines: [lineOf('lower', 10_000, 9_810, 9_880), lineOf('normal', 10_000, 10_000, 10_030), lineOf('upper', 10_000, 10_190, 10_180), null] })
    const still: DrawnLevel = { words: 'If nothing moves', look: 'still', minutes: [3, 4, 5].map(closeOf), levels: [100, 100, 100.4], across: false }
    cloud.draw({ ...drawn(picture), levels: [still] })
    expect(words(over()).map((each) => each.words)).toEqual(['Lower extreme', 'Normal', 'Upper extreme'])
  })

  it('leaves the words of a level out of a small chart, and keeps its line', () => {
    const { cloud, over } = cloudOn()
    const levels: DrawnLevel[] = [{ words: 'R1', look: 'pivot', minutes: [closeOf(1), closeOf(5)], levels: [102.5, 102.5], across: true }]
    cloud.draw({ ...drawn(answer()), levels })
    const small = over({ width: 300, height: 150 })
    expect(words(small).map((each) => each.words)).not.toContain('R1')
    expect(strokes(small)[0].path).toEqual([[0, 75], [40, 75]])
    expect(words(over()).map((each) => each.words)).toContain('R1')
  })

  it('asks the scale for room for its edges and its lines in view, and for none when nothing of it is in view', () => {
    const { cloud, range } = cloudOn()
    expect(range(0, 10)).toBeNull()
    cloud.draw({ ...EMPTY, drawing: { ...drawingIn(answer()), outline: null, trace: null } })
    expect(range(0, 10)?.priceRange).toEqual({ minValue: 97, maxValue: 103.1 })
    expect(range(START_SLOT, START_SLOT)?.priceRange).toEqual({ minValue: 100, maxValue: 100 })
    expect(range(0, 1)).toBeNull()
    cloud.draw(drawn(answer()))
    expect(range(0, 1)?.priceRange).toEqual({ minValue: 98, maxValue: 102 })
  })

  it('holds one unseen level at the end of the day, so the chart has a scale wherever it is looked at', () => {
    const { cloud, anchor, updates } = cloudOn()
    expect(anchor()).toEqual([])
    cloud.draw(drawn(answer(), PUT))
    expect(anchor()).toEqual([{ time: expect.any(Number) as number, value: 50 }])
    expect(tsAt((anchor()[0] as { time: number }).time)).toBe(CLOCK.last)
    expect(updates.count).toBeGreaterThan(0)
    cloud.draw(EMPTY)
    expect(anchor()).toEqual([])
  })

  it("holds that level at the market's own last close where no path is drawn, so the market's line is drawn there too", () => {
    const { cloud, anchor, anchored } = cloudOn()
    cloud.setMarket({ minutes: [1, 2, 3].map(closeOf), levels: [98, 100, null] })
    expect(anchor()).toMatchObject([{ value: 100 }])
    cloud.draw(drawn(answer(), PUT))
    expect(anchor()).toMatchObject([{ value: 50 }])
    const before = anchored.count
    cloud.setMarket({ minutes: [1, 2, 3].map(closeOf), levels: [98, 100, 101] })
    expect(anchor()).toMatchObject([{ value: 50 }])
    expect(anchored.count).toBe(before)
    cloud.setMarket(null)
    cloud.draw(EMPTY)
    expect(anchor()).toEqual([])
  })

  it('draws the ten closest paths thin and solid, from the kept minute on, under the three lines, each with its rank at its end', () => {
    const { cloud, over, range } = cloudOn()
    const closest = closestLines(rankedAnswer(), SPOT)
    cloud.draw({ ...drawn(answer()), closest })
    const ten = strokes(over()).slice(0, 10)
    expect(ten.map(({ colour }) => colour).toSorted()).toEqual(THEME.closest.toSorted())
    expect(ten.every(({ wide, dash, alpha }) => wide === 1.25 && dash.length === 0 && alpha === 1)).toBe(true)
    expect(ten[0].path).toEqual([[0, 100], [10, 100], [20, 99], [30, 98], [40, 70]])
    expect(strokes(over())[10]).toMatchObject({ colour: THEME.loss, wide: 2 })
    const named = words(over())
    expect(named.slice(0, 10).map((each) => [each.words, each.at[0]])).toEqual(closest.map(({ rank }) => [String(rank), 54]))
    const ys = named.slice(0, 10).map(({ at }) => at[1])
    expect(ys.slice(1).every((y, at) => y - ys[at] >= 10.99)).toBe(true)
    expect(named.slice(10).map((each) => [each.words, each.at[0]])).toEqual([['Lower extreme', 98], ['Normal', 98], ['Upper extreme', 98]])
    expect(range(0, 10)?.priceRange.minValue).toBe(95.8)
  })

  it('lifts one of the ten over the others, and none when it is not among them', () => {
    const { cloud, over } = cloudOn()
    const closest = closestLines(rankedAnswer(), SPOT)
    cloud.draw({ ...EMPTY, closest })
    const looks = () => strokes(over()).slice(0, 10).map(({ wide, alpha }) => [wide, alpha])
    cloud.lift(closest[3].path)
    expect(looks()).toEqual(closest.map((_, at) => (at === 3 ? [3, 1] : [1.25, 0.3])))
    cloud.lift(5)
    expect(looks()).toEqual(closest.map(() => [1.25, 1]))
    expect(cloud.pathAt(40, 72)).toBe(closest[0].path)
    expect(cloud.pathAt(40, 63)).toBeNull()
  })

  it('leaves the ranks out of a chart too low or too narrow for them, and keeps the lines', () => {
    const { cloud, over } = cloudOn()
    cloud.draw({ ...drawn(answer()), closest: closestLines(rankedAnswer(), SPOT) })
    for (const size of [{ width: 400, height: 100 }, { width: 100, height: 200 }]) {
      expect(words(over(size)).map((each) => each.words)).not.toContain('1')
      expect(strokes(over(size)).length).toBeGreaterThanOrEqual(13)
    }
  })

  it('draws nothing while the chart has no place for the day', () => {
    const { cloud, placed, under, over } = cloudOn()
    cloud.draw(drawn(answer()))
    placed.timeToCoordinate = () => null
    expect([...under(), ...over()]).toEqual([])
  })
})
