import {
  type AutoscaleInfo,
  CandlestickSeries,
  CrosshairMode,
  type IChartApi,
  type IPriceLine,
  type ISeriesApi,
  type ISeriesMarkersPluginApi,
  LineSeries,
  type Logical,
  LineStyle,
  type MouseEventParams,
  type SeriesType,
  type Time,
  type UTCTimestamp,
  createChart,
  createSeriesMarkers,
} from 'lightweight-charts'
import type { ChartTheme } from '../../charts/chartTheme'
import { chartTime, tsAt } from '../../charts/chartTime'
import { rootFontPixels } from '../../charts/figures'
import { type Mark, type PlacedMark, fillsAt, markersOf, placed } from '../../charts/fillMarks'
import type { PositionBox } from './boxes'
import { type Bar, type LineAt, candleStart } from './candles'
import { conditionMarkers, createConditionLayer } from './conditionLayer'
import type { ConditionLine, ConditionMark } from './conditionLines'
import { createDayFrame } from './dayFrame'
import { type FreeLevel, createFreeLevels } from './freeLevels'
import { createIndicatorLayer } from './indicatorLayer'
import type { IndicatorLine } from './indicatorLines'
import type { Style } from './layouts'
import type { Anchor } from './measure'
import { type PnlLine, createPnlArea } from './pnlArea'
import { createPositionBoxes } from './positionBoxes'
import { floored } from './priceFloor'
import { holdAxisWidth } from './steadyAxis'

const TRANSPARENT = 'transparent'
const TICK_REM = 0.6875
const LINE_WIDTH = 2
const SPACING = { candles: 8, line: 3 } as const
const RIGHT_BARS = 6
const LEAST_SPACING = 0.001
const MINUTE = 60
const PRICE = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })

export interface AverageLine {
  price: number
  title: string
  sold: boolean
}

export interface Pointed {
  time: number
  x: number
  y: number
}

export interface Placed {
  x: number
  y: number
}

export interface PointedAt {
  start: number
  price: number
}

export interface StrategyDrawing {
  boxes: readonly PositionBox[]
  free: readonly FreeLevel[]
  position: number
  origin: number
  width: number
  showBoxes: boolean
  lines: readonly ConditionLine[]
  marks: readonly ConditionMark[]
  pnl?: PnlLine | null
}

export interface PaneChart {
  setStrategy: (drawing: StrategyDrawing) => void
  setFloor: (fraction: number | null) => void
  boxAt: (x: number, y: number) => PositionBox | null
  drawBars: (bars: readonly Bar[], fresh: boolean) => void
  drawLine: (points: readonly LineAt[], fresh: boolean) => void
  setMarks: (marks: readonly Mark[]) => void
  setAverages: (lines: readonly AverageLine[]) => void
  setTheme: (theme: ChartTheme) => void
  drawIndicators: (lines: readonly IndicatorLine[], fresh: boolean) => void
  setWidth: (width: number) => void
  setFrame: (slots: readonly number[]) => void
  setFit: (on: boolean) => void
  fillsNear: (x: number) => readonly string[] | undefined
  anchorAt: (x: number, y: number) => Anchor | null
  placeOf: (anchor: Anchor) => Placed | null
  onRange: (moved: () => void) => () => void
  holdStill: (still: boolean) => void
  latest: () => void
  whole: () => void
  attach: <Layer>(make: (chart: IChartApi, price: ISeriesApi<SeriesType>) => Layer) => Layer
  pointAt: (place: PointedAt | null) => void
  remove: () => void
}

export function priceText(value: number) {
  return PRICE.format(value)
}

function optionsFor(theme: ChartTheme) {
  const line = { color: theme.muted, labelBackgroundColor: theme.accent, style: LineStyle.Dashed }
  return {
    layout: {
      background: { color: TRANSPARENT },
      textColor: theme.muted,
      fontFamily: theme.mono,
      fontSize: TICK_REM * rootFontPixels(),
    },
    grid: { vertLines: { color: theme.grid }, horzLines: { color: theme.grid } },
    crosshair: { mode: CrosshairMode.Normal, vertLine: line, horzLine: line },
    rightPriceScale: { borderColor: theme.axis },
    timeScale: { borderColor: theme.axis },
  }
}

function seriesFor(style: Style, theme: ChartTheme) {
  return style === 'candles'
    ? { upColor: theme.gain, downColor: theme.loss, wickUpColor: theme.gain, wickDownColor: theme.loss, borderVisible: false }
    : { color: theme.series[0], lineWidth: LINE_WIDTH as 2 }
}

function barDatum({ start, candle }: Bar) {
  if (candle === null) {
    return { time: chartTime(start) }
  }
  const { open, high, low, close } = candle
  return { time: chartTime(start), open, high, low, close }
}

function lineDatum({ ts, value }: LineAt) {
  return value === null ? { time: chartTime(ts) } : { time: chartTime(ts), value }
}

function broken(points: readonly LineAt[]) {
  return points.map((point, at) =>
    point.value !== null && points[at + 1]?.value === null ? { ...lineDatum(point), color: TRANSPARENT } : lineDatum(point),
  )
}

export function createPaneChart(
  box: HTMLElement,
  style: Style,
  theme: ChartTheme,
  onPoint: (pointed: Pointed | null) => void,
): PaneChart {
  const spacing = SPACING[style]
  const chart: IChartApi = createChart(box, {
    ...optionsFor(theme),
    autoSize: true,
    localization: { priceFormatter: priceText },
    timeScale: {
      ...optionsFor(theme).timeScale,
      timeVisible: true,
      rightOffset: RIGHT_BARS,
      barSpacing: spacing,
      minBarSpacing: LEAST_SPACING,
      allowShiftVisibleRangeOnWhitespaceReplacement: true,
    },
  })
  const format = { priceFormat: { type: 'custom' as const, formatter: priceText, minMove: 0.01 }, priceLineVisible: false }
  const series: ISeriesApi<SeriesType> =
    style === 'candles' ? chart.addSeries(CandlestickSeries, format) : chart.addSeries(LineSeries, format)
  const markers: ISeriesMarkersPluginApi<Time> = createSeriesMarkers(series, [])
  const day = createDayFrame(chart)
  const indicators = createIndicatorLayer(chart, box, theme)
  const axis = holdAxisWidth(chart)
  let clock = { origin: 0, width: 1 }
  const xAt = (start: number) => chart.timeScale().timeToCoordinate(chartTime(start) as UTCTimestamp)
  const xOf = (ts: number) => xAt(candleStart(ts, clock.origin, clock.width))
  const inView = () => {
    const range = chart.timeScale().getVisibleRange()
    const { barSpacing } = chart.timeScale().options()
    return range === null ? null : { from: tsAt(Number(range.from)), to: tsAt(Number(range.to)), spacing: barSpacing }
  }
  const area = createPnlArea({ xAt, inView }, theme)
  series.attachPrimitive(area.primitive)
  const boxes = createPositionBoxes({ xOf }, theme)
  series.attachPrimitive(boxes.primitive)
  const free = createFreeLevels(chart, theme)
  const conditions = createConditionLayer(chart, theme)
  let fired: readonly ConditionMark[] = []
  let times: number[] = []
  let marks: readonly Mark[] = []
  let shown: PlacedMark[] = []
  let averages: IPriceLine[] = []
  let lastLine: LineAt | null = null
  let colours = theme
  let isBars = style === 'candles'

  series.applyOptions(seriesFor(style, theme))
  chart.subscribeCrosshairMove(({ point, time }: MouseEventParams<Time>) => {
    onPoint(point === undefined || time === undefined ? null : { time: Number(time), x: point.x, y: point.y })
  })

  function placeMarks() {
    shown = placed(marks, times, isBars)
    const all = [...markersOf(shown, colours), ...conditionMarkers(fired, colours)]
    markers.setMarkers(all.toSorted((left, right) => Number(left.time) - Number(right.time)))
  }

  function took(time: number) {
    if (times.at(-1) !== time) {
      times.push(time)
      return true
    }
    return false
  }

  return {
    setFloor(fraction) {
      series.applyOptions({ autoscaleInfoProvider: (original: () => AutoscaleInfo | null) => floored(original(), fraction) })
    },
    boxAt: (x, y) => boxes.at(x, y),
    setStrategy(drawing) {
      clock = { origin: drawing.origin, width: drawing.width }
      area.draw({ ...clock, pnl: drawing.pnl ?? null, boxes: drawing.boxes, shown: drawing.showBoxes })
      boxes.setShown(drawing.showBoxes)
      boxes.draw(drawing.boxes, drawing.position)
      free.draw(drawing.free)
      conditions.draw(drawing.lines)
      fired = drawing.marks
      placeMarks()
      axis.drawn()
    },
    drawBars(bars, fresh) {
      if (fresh) {
        times = bars.filter(({ candle }) => candle !== null).map(({ start }) => chartTime(start))
        series.setData(bars.map(barDatum))
        chart.timeScale().scrollToRealTime()
        placeMarks()
        axis.afresh()
        return
      }
      const grew = bars.map((bar) => {
        series.update(barDatum(bar))
        return bar.candle !== null && took(chartTime(bar.start))
      })
      if (grew.includes(true)) {
        placeMarks()
      }
      axis.drawn()
    },
    drawLine(points, fresh) {
      if (fresh) {
        times = points.filter((point) => point.value !== null).map((point) => chartTime(point.ts))
        series.setData(broken(points))
        chart.timeScale().scrollToRealTime()
        lastLine = points.at(-1) ?? null
        placeMarks()
        axis.afresh()
        return
      }
      for (const point of points) {
        if (point.value === null && lastLine !== null && lastLine.value !== null) {
          series.update({ ...lineDatum(lastLine), color: TRANSPARENT })
        }
        series.update(lineDatum(point))
        lastLine = point
        if (point.value !== null) {
          took(chartTime(point.ts))
        }
      }
      if (points.length > 0) {
        placeMarks()
      }
      axis.drawn()
    },
    setMarks(next) {
      marks = next
      placeMarks()
    },
    setAverages(lines) {
      averages.forEach((line) => series.removePriceLine(line))
      averages = lines.map(({ price, title, sold }) =>
        series.createPriceLine({
          price,
          title,
          color: sold ? colours.loss : colours.gain,
          lineWidth: 1,
          lineStyle: LineStyle.Dashed,
          axisLabelVisible: true,
        }),
      )
      axis.drawn()
    },
    setTheme(next) {
      colours = next
      chart.applyOptions(optionsFor(next))
      series.applyOptions(seriesFor(style, next))
      indicators.setTheme(next)
      area.setTheme(next)
      boxes.setTheme(next)
      free.setTheme(next)
      conditions.setTheme(next)
      placeMarks()
    },
    drawIndicators(lines, fresh) {
      indicators.draw(lines, fresh)
      axis.drawn()
    },
    setWidth(width) {
      isBars = width > 1
      chart.applyOptions({ timeScale: { secondsVisible: width < MINUTE } })
    },
    setFrame: (slots) => day.set(slots),
    setFit: (on) => day.fit(on),
    fillsNear(x) {
      const scale = chart.timeScale()
      const reach = 0.75 * rootFontPixels()
      const told = fired.map((mark) => [chartTime(mark.ts), [mark.text]] as const)
      const near = [...fillsAt(shown), ...told]
        .map(([time, lines]) => ({ lines, away: Math.abs((scale.timeToCoordinate(time as UTCTimestamp) ?? Infinity) - x) }))
        .filter((each) => each.away <= reach)
      return near.toSorted((left, right) => left.away - right.away).at(0)?.lines
    },
    anchorAt(x, y) {
      const panes = chart.panes()
      if (panes.length > 1 && y > panes[0].getHeight()) {
        return null
      }
      const logical = chart.timeScale().coordinateToLogical(x)
      const price = series.coordinateToPrice(y)
      return logical === null || price === null ? null : { logical: Number(logical), price: Number(price) }
    },
    placeOf({ logical, price }) {
      const x = chart.timeScale().logicalToCoordinate(logical as Logical)
      const y = series.priceToCoordinate(price)
      return x === null || y === null ? null : { x: Number(x), y: Number(y) }
    },
    onRange(moved) {
      const scale = chart.timeScale()
      scale.subscribeVisibleLogicalRangeChange(moved)
      return () => scale.unsubscribeVisibleLogicalRangeChange(moved)
    },
    holdStill(still) {
      chart.applyOptions({ handleScroll: !still, handleScale: !still })
    },
    latest: () => day.latest(times.at(-1), RIGHT_BARS),
    whole: () => day.whole(),
    attach: (make) => make(chart, series),
    pointAt(place) {
      const hasScale = place !== null && chart.panes()[0].getSeries().some((each) => each.priceToCoordinate(place.price) !== null)
      if (hasScale) {
        chart.setCrosshairPosition(place.price, chartTime(place.start), series)
      } else {
        chart.clearCrosshairPosition()
      }
    },
    remove() {
      axis.stop()
      day.stop()
      chart.remove()
    },
  }
}
