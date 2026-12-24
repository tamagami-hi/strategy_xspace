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

export interface PnlScale {
  xAt: (start: number) => number | null
  inView: () => { from: number; to: number; spacing: number } | null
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

export function pnlRuns({ seconds, values }: PnlLine, origin: number, width: number, from: number, to: number, apart = 1): PnlBar[][] {
  const span = width * SECOND_MS
  const column = apart * span
  const runs: PnlBar[][] = []
  let run: PnlBar[] = []
  let newest: PnlBar = { start: Number.NEGATIVE_INFINITY, value: 0 }
  let columnEnd = Number.NEGATIVE_INFINITY
  for (let at = reachedBy(seconds, from - 1); at < seconds.length && seconds[at] <= to; at += 1) {
    const paise = values[at]
    if (paise === null || paise === undefined) {
      continue
    }
    const value = paise / PAISE_PER_RUPEE
    const isSameBar = seconds[at] <= newest.start + (width === 1 ? 0 : span)
    const start = isSameBar ? newest.start : candleStart(seconds[at], origin, width)
    const isApart = start - newest.start > span
    if (isSameBar || (!isApart && start < columnEnd && run.length > 1)) {
      newest.start = start
      newest.value = value
      continue
    }
    newest = { start, value }
    if (isApart) {
      run = [newest]
      runs.push(run)
    } else {
      run.push(newest)
    }
    columnEnd = origin + (Math.floor((start - origin) / column) + 1) * column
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

export function createPnlArea({ xAt, inView }: PnlScale, theme: ChartTheme): PnlArea {
  let drawing = NOTHING
  let colours = theme
  let attached: SeriesAttachedParameter<Time> | null = null

  const yOf = (price: number) => attached?.series.priceToCoordinate(price) ?? null

  function pointsOf(run: readonly PnlBar[]): Point[] {
    const points = run.flatMap(({ start, value }) => {
      const [x, y] = [xAt(start), yOf(value)]
      return x === null || y === null ? [] : [{ x, y }]
    })
    return points.length === 1 ? [points[0], { x: points[0].x + LEAST_WIDTH, y: points[0].y }] : points
  }

  function runsInView(pnl: PnlLine, box: PositionBox) {
    const view = inView()
    if (view === null) {
      return []
    }
    const { origin, width } = drawing
    const span = width * SECOND_MS
    const [from, to] = [Math.max(box.from, view.from - span), Math.min(box.to, view.to + 2 * span)]
    return pnlRuns(pnl, origin, width, from, to, Math.max(1, Math.floor(LEAST_WIDTH / view.spacing)))
  }

  function fillBox(scope: Scope, pnl: PnlLine, box: PositionBox) {
    const base = yOf(box.entry)
    if (base === null) {
      return
    }
    scope.context.globalAlpha = box.open ? 1 : FAINT
    for (const run of runsInView(pnl, box)) {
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
