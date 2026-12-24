import type {
  AutoscaleInfo,
  IPrimitivePaneRenderer,
  IPrimitivePaneView,
  ISeriesPrimitive,
  ISeriesPrimitiveAxisView,
  SeriesAttachedParameter,
  Time,
} from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import { rootFontPixels } from '../../charts/figures'
import { type BoxEdge, type PositionBox, boxReading, riskReward } from './boxes'

type Target = Parameters<IPrimitivePaneRenderer['draw']>[0]
type Scope = Parameters<Parameters<Target['useMediaCoordinateSpace']>[0]>[0]

export const ZONE_ALPHA = 0.16
export const FAINT = 0.45
export const LEAST_WIDTH = 1
const LABEL_REM = 0.6875
const TICK_REM = 0.375
const GAP_REM = 0.25
const DASH_REM = [0.25, 0.1875]
const NO_DASH: number[] = []
const PRICE = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })

export interface BoxClock {
  xOf: (ts: number) => number | null
}

export interface PositionBoxes {
  primitive: ISeriesPrimitive<Time>
  at: (x: number, y: number) => PositionBox | null
  draw: (boxes: readonly PositionBox[], position: number) => void
  setTheme: (theme: ChartTheme) => void
  setShown: (shown: boolean) => void
}

export function tinted(colour: string, alpha: number): string {
  const hex = /^#([0-9a-f]{6})$/i.exec(colour.trim())
  if (hex !== null) {
    const value = Number.parseInt(hex[1], 16)
    return `rgba(${(value >> 16) & 255}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`
  }
  const rgb = /^rgba?\(([^)]+)\)$/i.exec(colour.trim())
  if (rgb !== null) {
    const [red, green, blue] = rgb[1].split(',').map((part) => part.trim())
    return `rgba(${red}, ${green}, ${blue}, ${alpha})`
  }
  return colour
}

export function levelsOf(boxes: readonly PositionBox[]): number[] {
  return boxes.flatMap((box) => [box.entry, ...[...box.stops, ...box.targets, ...box.best].map((edge) => edge.price)])
}

export function createPositionBoxes(clock: BoxClock, theme: ChartTheme): PositionBoxes {
  let boxes: readonly PositionBox[] = []
  let position = 0
  let colours = theme
  let shown = true
  let attached: SeriesAttachedParameter<Time> | null = null

  const yOf = (price: number) => attached?.series.priceToCoordinate(price) ?? null

  function zone(scope: Scope, edges: readonly BoxEdge[], entry: number, fill: string) {
    const { context } = scope
    const from = yOf(entry)
    for (const edge of edges) {
      const [left, right, to] = [clock.xOf(edge.from), clock.xOf(edge.to), yOf(edge.price)]
      if (left === null || right === null || to === null || from === null) {
        continue
      }
      context.fillStyle = fill
      context.fillRect(left, Math.min(from, to), Math.max(right - left, LEAST_WIDTH), Math.abs(to - from))
    }
  }

  function pixelsApart(edges: readonly BoxEdge[]): BoxEdge[] {
    const apart: BoxEdge[] = []
    let last: number | null = null
    for (const edge of edges) {
      const left = clock.xOf(edge.from)
      if (last !== null && left !== null && left - last < LEAST_WIDTH) {
        apart[apart.length - 1] = { ...edge, from: apart[apart.length - 1].from }
      } else {
        apart.push(edge)
        last = left
      }
    }
    return apart
  }

  function atRisk(box: PositionBox) {
    return box.leg === null ? pixelsApart(box.stops.filter((edge) => edge.price < box.entry)) : box.stops
  }

  function line(scope: Scope, edges: readonly BoxEdge[], colour: string, dash: number[]) {
    const { context } = scope
    context.strokeStyle = colour
    context.setLineDash(dash)
    context.lineWidth = 1
    for (const edge of edges) {
      const [left, right, y] = [clock.xOf(edge.from), clock.xOf(edge.to), yOf(edge.price)]
      if (left === null || right === null || y === null) {
        continue
      }
      context.beginPath()
      context.moveTo(left, y)
      context.lineTo(right, y)
      context.stroke()
    }
  }

  function tick(scope: Scope, box: PositionBox) {
    const decision = box.exit?.decision ?? box.exit?.ts
    const edges = box.exit?.reason === 'target' ? box.targets : box.stops
    const price = edges.at(-1)?.price ?? box.entry
    const [x, y] = [decision === undefined ? null : clock.xOf(decision), yOf(price)]
    if (x === null || y === null) {
      return
    }
    const reach = TICK_REM * rootFontPixels()
    scope.context.setLineDash(NO_DASH)
    scope.context.strokeStyle = colours.text
    scope.context.beginPath()
    scope.context.moveTo(x, y - reach)
    scope.context.lineTo(x, y + reach)
    scope.context.stroke()
  }

  function label(scope: Scope, box: PositionBox) {
    const [x, y] = [clock.xOf(box.to), yOf(box.entry)]
    if (x === null || y === null) {
      return
    }
    scope.context.font = `${LABEL_REM}rem ${colours.mono}`
    scope.context.fillStyle = colours.text
    scope.context.textBaseline = 'bottom'
    const gap = GAP_REM * rootFontPixels()
    const text = boxReading(box, riskReward(box, position).now)
    const wide = scope.context.measureText(text).width
    const room = scope.mediaSize.width - x - gap
    scope.context.fillText(text, room < wide ? x - gap - wide : x + gap, y - gap)
  }

  function drawBox(scope: Scope, box: PositionBox) {
    const alpha = box.open ? 1 : FAINT
    scope.context.globalAlpha = alpha
    zone(scope, atRisk(box), box.entry, tinted(colours.loss, ZONE_ALPHA))
    zone(scope, box.targets, box.entry, tinted(colours.gain, ZONE_ALPHA))
    zone(scope, pixelsApart(box.best), box.entry, tinted(colours.gain, ZONE_ALPHA))
    const dash = DASH_REM.map((part) => part * rootFontPixels())
    line(scope, [{ from: box.from, to: box.to, price: box.entry }], colours.text, dash)
    line(scope, box.stops, colours.loss, NO_DASH)
    line(scope, box.targets, colours.gain, NO_DASH)
    if (box.exit !== null) {
      tick(scope, box)
    } else {
      label(scope, box)
    }
    scope.context.globalAlpha = 1
  }

  const renderer: IPrimitivePaneRenderer = {
    draw(target) {
      if (!shown || attached === null) {
        return
      }
      target.useMediaCoordinateSpace((scope) => boxes.forEach((box) => drawBox(scope, box)))
    },
  }
  const view: IPrimitivePaneView = { zOrder: () => 'bottom', renderer: () => renderer }

  function axisView(price: number, colour: string): ISeriesPrimitiveAxisView {
    return {
      coordinate: () => yOf(price) ?? -1,
      text: () => PRICE.format(price),
      textColor: () => colours.surface,
      backColor: () => colour,
      visible: () => shown && yOf(price) !== null,
    }
  }

  const primitive: ISeriesPrimitive<Time> = {
    attached: (param) => {
      attached = param
    },
    detached: () => {
      attached = null
    },
    paneViews: () => [view],
    priceAxisViews: () =>
      boxes
        .filter((box) => box.open)
        .flatMap((box) => [
          ...box.stops.slice(-1).map((edge) => axisView(edge.price, colours.loss)),
          ...box.targets.slice(-1).map((edge) => axisView(edge.price, colours.gain)),
        ]),
    autoscaleInfo: (): AutoscaleInfo | null => {
      const prices = shown ? levelsOf(boxes) : []
      return prices.length === 0 ? null : { priceRange: { minValue: Math.min(...prices), maxValue: Math.max(...prices) } }
    },
  }

  function holding(box: PositionBox, x: number, y: number) {
    const [left, right] = [clock.xOf(box.from), clock.xOf(box.to)]
    const ys = levelsOf([box]).flatMap((price) => {
      const y = yOf(price)
      return y === null ? [] : [Number(y)]
    })
    return left !== null && right !== null && ys.length > 0 && x >= left && x <= right && y >= Math.min(...ys) && y <= Math.max(...ys)
  }

  return {
    primitive,
    at: (x, y) => (shown ? (boxes.findLast((box) => holding(box, x, y)) ?? null) : null),
    draw(next, at) {
      boxes = next
      position = at
      attached?.requestUpdate()
    },
    setTheme(next) {
      colours = next
      attached?.requestUpdate()
    },
    setShown(next) {
      shown = next
      attached?.requestUpdate()
    },
  }
}
