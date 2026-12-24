import type { IPrimitivePaneRenderer, IPrimitivePaneView, ISeriesPrimitive, SeriesAttachedParameter, Time } from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import type { PositionBox } from './boxes'
import { candleStart } from './candles'
import { reachedBy } from './daySeries'
import { FAINT, LEAST_WIDTH, ZONE_ALPHA, tinted } from './positionBoxes'

type Target = Parameters<IPrimitivePaneRenderer['draw']>[0]
type Scope = Parameters<Parameters<Target['useMediaCoordinateSpace']>[0]>[0]

const SECOND_MS = 1_000
const PAISE_PER_RUPEE = 100

export interface PnlLine {
  seconds: readonly number[]
  values: readonly (number | null)[]
}

export interface PnlBar {
  start: number
  value: number
}

export interface PnlDrawing {
  pnl: PnlLine | null
  boxes: readonly PositionBox[]
  origin: number
  width: number
  shown: boolean
}

export interface PnlArea {
  primitive: ISeriesPrimitive<Time>
  draw: (drawing: PnlDrawing) => void
  setTheme: (theme: ChartTheme) => void
}

interface Point {
  x: number
  y: number
}

const NOTHING: PnlDrawing = { pnl: null, boxes: [], origin: 0, width: 1, shown: false }

export function pnlRuns({ seconds, values }: PnlLine, origin: number, width: number, from: number, to: number): PnlBar[][] {
  const runs: PnlBar[][] = []
  let last = Number.NEGATIVE_INFINITY
  for (let at = reachedBy(seconds, from - 1); at < seconds.length && seconds[at] <= to; at += 1) {
    const paise = values[at]
    if (paise === null || paise === undefined) {
      continue
    }
    const bar = { start: candleStart(seconds[at], origin, width), value: paise / PAISE_PER_RUPEE }
    const run = runs.at(-1)
    if (run !== undefined && bar.start === last) {
      run[run.length - 1] = bar
    } else if (run !== undefined && bar.start === last + width * SECOND_MS) {
      run.push(bar)
    } else {
      runs.push([bar])
    }
    last = bar.start
  }
  return runs
}

function fillSide({ context, mediaSize }: Scope, points: readonly Point[], base: number, side: { top: number; height: number; colour: string }) {
  context.save()
  context.beginPath()
  context.rect(0, side.top, mediaSize.width, side.height)
  context.clip()
  context.beginPath()
  context.moveTo(points[0].x, base)
  points.forEach(({ x, y }) => context.lineTo(x, y))
  context.lineTo(points[points.length - 1].x, base)
  context.closePath()
  context.fillStyle = side.colour
  context.fill()
  context.restore()
}

export function createPnlArea(xAt: (start: number) => number | null, theme: ChartTheme): PnlArea {
  let drawing = NOTHING
  let colours = theme
  let attached: SeriesAttachedParameter<Time> | null = null

  const yOf = (price: number) => attached?.series.priceToCoordinate(price) ?? null

  function pointsOf(run: readonly PnlBar[]): Point[] {
    const end = run.length - 1
    const [left, right] = [xAt(run[0].start), xAt(run[end].start)]
    if (left === null || right === null) {
      return []
    }
    const step = end === 0 ? LEAST_WIDTH : (right - left) / end
    const apart = Math.max(1, Math.floor(LEAST_WIDTH / step))
    const points = run.flatMap(({ value }, at) => {
      const y = at % apart === 0 || at === end ? yOf(value) : null
      return y === null ? [] : [{ x: left + at * step, y }]
    })
    return end === 0 ? points.flatMap(({ x, y }) => [{ x, y }, { x: x + LEAST_WIDTH, y }]) : points
  }

  function fillBox(scope: Scope, pnl: PnlLine, box: PositionBox) {
    const base = yOf(box.entry)
    if (base === null) {
      return
    }
    scope.context.globalAlpha = box.open ? 1 : FAINT
    for (const run of pnlRuns(pnl, drawing.origin, drawing.width, box.from, box.to)) {
      const points = pointsOf(run)
      if (points.length > 0) {
        fillSide(scope, points, base, { top: 0, height: base, colour: tinted(colours.gain, ZONE_ALPHA) })
        fillSide(scope, points, base, { top: base, height: scope.mediaSize.height - base, colour: tinted(colours.loss, ZONE_ALPHA) })
      }
    }
    scope.context.globalAlpha = 1
  }

  const renderer: IPrimitivePaneRenderer = {
    draw(target) {
      const { pnl, boxes, shown } = drawing
      if (shown && pnl !== null && attached !== null) {
        target.useMediaCoordinateSpace((scope) => boxes.forEach((box) => fillBox(scope, pnl, box)))
      }
    },
  }
  const view: IPrimitivePaneView = { zOrder: () => 'bottom', renderer: () => renderer }

  return {
    primitive: {
      attached: (param) => {
        attached = param
      },
      detached: () => {
        attached = null
      },
      paneViews: () => [view],
    },
    draw(next) {
      drawing = next
      attached?.requestUpdate()
    },
    setTheme(next) {
      colours = next
      attached?.requestUpdate()
    },
  }
}
