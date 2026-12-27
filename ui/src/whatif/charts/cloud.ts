import {
  type AutoscaleInfo,
  type IChartApi,
  type IPrimitivePaneRenderer,
  type IPrimitivePaneView,
  type ISeriesApi,
  type ISeriesPrimitive,
  LineSeries,
  type PrimitivePaneViewZOrder,
  type SeriesAttachedParameter,
  type Time,
} from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import { chartTime } from '../../charts/chartTime'
import { type ClosestLine, pathNear } from './closest'
import { cloudImage, cloudPixels } from './cloudImage'
import { type DayClock, NO_CLOCK, placeIn } from './dayClock'
import type { DrawnLevel, TimedLevels } from './levels'
import { paintNames } from './lineNames'
import { HAIR_REM, type Look, type Place, SOLID, type Scope, closestLook, levelLook, lineLook, rightOf, stroke, strokeLevels } from './paint'
import type { Counts, Drawing, Level, TimedEdges } from './picture'

const UNSEEN = { color: 'transparent', lastValueVisible: false, priceLineVisible: false, crosshairMarkerVisible: false }
const MINUTE_MS = 60_000
const SECOND_MS = 1000
const FIRST_CLOUD_ALPHA = 0.5
const EDGE_DASH = [0.25, 0.1875]
const MIDDLE_DASH = [0.0625, 0.1875]

export interface Shown {
  drawing: Drawing | null
  real: TimedLevels | null
  levels: readonly DrawnLevel[]
  closest: readonly ClosestLine[]
  hasLongNote?: boolean
}

export interface Cloud {
  draw: (shown: Shown) => void
  lift: (path: number | null) => void
  pathAt: (x: number, y: number) => number | null
  setMarket: (market: TimedLevels | null) => void
  setClock: (clock: DayClock) => void
  setTheme: (theme: ChartTheme) => void
}

interface Image {
  counts: Counts['counts']
  colour: string
  canvas: HTMLCanvasElement | null
}

const NOTHING: Shown = { drawing: null, real: null, levels: [], closest: [] }

function reachOf({ drawing, real, closest }: Shown): TimedLevels[] {
  const beside = [...closest, ...(real === null ? [] : [real])]
  if (drawing === null) {
    return beside
  }
  const { minutes, edges, lines, outline, trace } = drawing
  const bands = [{ minutes, ...edges }, outline, trace].filter((band) => band !== null)
  return [
    ...bands.flatMap((band) => [band.lower, band.upper].map((levels) => ({ minutes: band.minutes, levels }))),
    ...lines.map(({ levels }) => ({ minutes, levels })),
    ...beside,
  ]
}

function spanOf(shown: Shown, clock: DayClock, from: number, to: number): AutoscaleInfo | null {
  let [minValue, maxValue] = [Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]
  for (const { minutes, levels } of reachOf(shown)) {
    levels.forEach((level, at) => {
      const place = placeIn(minutes[at], clock)
      if (level !== null && place >= from && place <= to) {
        minValue = Math.min(minValue, level)
        maxValue = Math.max(maxValue, level)
      }
    })
  }
  return minValue > maxValue ? null : { priceRange: { minValue, maxValue } }
}

export function createCloud(chart: IChartApi, theme: ChartTheme): Cloud {
  const unseen: ISeriesApi<'Line'> = chart.addSeries(LineSeries, UNSEEN)
  let clock = NO_CLOCK
  let shown = NOTHING
  let market: TimedLevels | null = null
  let above: number | null = null
  let colours = theme
  let image: Image | null = null
  let anchor: { value: Level; ts: number } = { value: null, ts: clock.last }
  let attached: SeriesAttachedParameter<Time> | null = null

  function placeOf(): Place | null {
    const scale = chart.timeScale()
    const [first, last] = [scale.timeToCoordinate(chartTime(clock.origin)), scale.timeToCoordinate(chartTime(clock.last))]
    if (first === null || last === null) {
      return null
    }
    const each = (last - first) / Math.max(1, (clock.last - clock.origin) / (clock.width * SECOND_MS))
    return { x: (ts) => first + placeIn(ts, clock) * each, y: (level) => unseen.priceToCoordinate(level) }
  }

  function imageOf(grid: Counts): HTMLCanvasElement | null {
    if (image === null || image.counts !== grid.counts || image.colour !== colours.muted) {
      image = { counts: grid.counts, colour: colours.muted, canvas: cloudImage(cloudPixels(grid, colours.muted)) }
    }
    return image.canvas
  }

  function counts({ context }: Scope, grid: Counts, minutes: readonly number[], { x, y }: Place) {
    const canvas = imageOf(grid)
    const [top, bottom] = [y(grid.from + grid.step * (canvas?.height ?? 0)), y(grid.from)]
    if (canvas === null || top === null || bottom === null) {
      return
    }
    const half = (x(minutes[0] + MINUTE_MS) - x(minutes[0])) / 2
    const left = x(minutes[0]) - half
    context.imageSmoothingEnabled = true
    context.drawImage(canvas, left, top, x(minutes[minutes.length - 1]) + half - left, bottom - top)
  }

  function band(scope: Scope, edges: TimedEdges | null, place: Place, look: Look) {
    if (edges !== null) {
      strokeLevels(scope, { minutes: edges.minutes, levels: edges.lower }, place, look)
      strokeLevels(scope, { minutes: edges.minutes, levels: edges.upper }, place, look)
    }
  }

  function under(scope: Scope, place: Place) {
    if (shown.drawing === null) {
      return
    }
    const { minute, minutes, edges, middle, grid, outline, trace } = shown.drawing
    const start = place.x(minute)
    const hair = { colour: colours.muted, rem: HAIR_REM, dash: SOLID }
    if (grid !== null) {
      rightOf(scope, start, () => counts(scope, grid, minutes, place))
    }
    band(scope, outline, place, { ...hair, alpha: FIRST_CLOUD_ALPHA })
    band(scope, trace, place, { ...hair, colour: colours.soft })
    rightOf(scope, start, () => {
      band(scope, { minutes, ...edges }, place, { ...hair, dash: EDGE_DASH })
      strokeLevels(scope, { minutes, levels: middle }, place, { ...hair, dash: MIDDLE_DASH })
    })
    stroke(scope, [{ x: start, y: 0 }, { x: start, y: scope.mediaSize.height }], { ...hair, colour: colours.axis })
  }

  function over(scope: Scope, place: Place) {
    const { drawing, real, levels, closest } = shown
    const liftOf = (path: number) => (above === null || !closest.some((line) => line.path === above) ? 'none' : path === above ? 'this' : 'another')
    levels.forEach((level) => strokeLevels(scope, level, place, levelLook(level.look, colours)))
    closest.forEach((line) => strokeLevels(scope, line, place, closestLook(line.slot, colours, liftOf(line.path))))
    if (market !== null) {
      strokeLevels(scope, market, place, lineLook('market', colours))
    }
    if (drawing !== null) {
      rightOf(scope, place.x(drawing.minute), () =>
        drawing.lines.forEach((line) => strokeLevels(scope, { minutes: drawing.minutes, levels: line.levels }, place, lineLook(line.name, colours))),
      )
    }
    if (real !== null) {
      strokeLevels(scope, real, place, lineLook('real', colours))
    }
    paintNames(scope, shown, place, colours)
  }

  function view(order: PrimitivePaneViewZOrder, paint: (scope: Scope, place: Place) => void): IPrimitivePaneView {
    const renderer: IPrimitivePaneRenderer = {
      draw(target) {
        const place = placeOf()
        if (place !== null) {
          target.useMediaCoordinateSpace((scope) => paint(scope, place))
        }
      },
    }
    return { zOrder: () => order, renderer: () => renderer }
  }

  const views = [view('bottom', under), view('normal', over)]
  const primitive: ISeriesPrimitive<Time> = {
    attached: (param) => {
      attached = param
    },
    detached: () => {
      attached = null
    },
    paneViews: () => views,
    autoscaleInfo: (from, to) => spanOf(shown, clock, from, to),
  }
  unseen.attachPrimitive(primitive)

  function drawnAgain() {
    const isKnown = (level: Level) => level !== null
    const value = [...(shown.drawing?.middle ?? []), ...(shown.real?.levels ?? [])].find(isKnown) ?? market?.levels.findLast(isKnown) ?? null
    if (value !== anchor.value || clock.last !== anchor.ts) {
      anchor = { value, ts: clock.last }
      unseen.setData(value === null ? [] : [{ time: chartTime(clock.last), value }])
    }
    attached?.requestUpdate()
  }

  return {
    lift(path) {
      above = path
      attached?.requestUpdate()
    },
    pathAt(x, y) {
      const place = shown.closest.length === 0 ? null : placeOf()
      return place === null ? null : pathNear(shown.closest, place, x, y)
    },
    setMarket(next) {
      market = next
      drawnAgain()
    },
    draw(next) {
      shown = next
      drawnAgain()
    },
    setClock(next) {
      clock = next
      drawnAgain()
    },
    setTheme(next) {
      colours = next
      attached?.requestUpdate()
    },
  }
}
