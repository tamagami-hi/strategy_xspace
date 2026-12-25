import {
  HistogramSeries,
  type IChartApi,
  type ISeriesApi,
  type ITimeScaleApi,
  LineSeries,
  type MouseEventParams,
  type Time,
  createChart,
} from 'lightweight-charts'
import { useEffect, useMemo, useRef, useState } from 'react'
import { createIndicatorLayer } from '../replay/charts/indicatorLayer'
import type { IndicatorLine } from '../replay/charts/indicatorLines'
import styles from '../styles/components.module.css'
import { type ChartTheme, chartTheme, useChartTheme } from './chartTheme'
import { chartTime } from './chartTime'
import { FillTip, type FillTipAt } from './FillTip'
import { type Mark, fillsAt, markersOf, placed } from './fillMarks'
import { rootFontPixels } from './figures'
import { createMarkLayer } from './markLayer'

const NO_MARKS: Mark[] = []
const NO_LINES: readonly IndicatorLine[] = []
const NO_NOTES: readonly string[] = []
const NO_FILLS: ReadonlyMap<number, readonly string[]> = new Map()
const TRANSPARENT = 'transparent'
const TICK_REM = 0.75
const MARK_REACH_REM = 0.75
const LINE_WIDTH = 2
const MIN_BAR_SPACING = 0.0001
const ZOOM_IN = 'Zoom in to see the fills'
const DAY_MS = 86_400_000
const WHOLE_HEIGHT = { scaleMargins: { top: 0, bottom: 0 } }

export interface LinePoint {
  ts: number
  value: number | null
}

export interface Band {
  from: number
  to: number
}

function bandData(points: LinePoint[], band: Band | null | undefined) {
  return points
    .filter(({ ts, value }) => band && value !== null && ts >= band.from && ts < band.to + DAY_MS)
    .map(({ ts }) => ({ time: chartTime(ts), value: 1 }))
}

function lineDatum({ ts, value }: LinePoint) {
  return value === null ? { time: chartTime(ts) } : { time: chartTime(ts), value }
}

function hidesNextSegment(point: LinePoint) {
  return { ...lineDatum(point), color: TRANSPARENT }
}

function lineData(points: LinePoint[]) {
  return points.map((point, index) =>
    point.value !== null && points[index + 1]?.value === null ? hidesNextSegment(point) : lineDatum(point),
  )
}

function drawnTimes(points: LinePoint[]): number[] {
  return points.filter((point) => point.value !== null).map((point) => chartTime(point.ts))
}

function sameTimes(left: readonly LinePoint[] | null, right: readonly LinePoint[]) {
  return left !== null && left.length === right.length && left.every(({ ts }, at) => ts === right[at].ts)
}

function formatOf(price: ((value: number) => string) | undefined, step: number) {
  return price ? { priceFormat: { type: 'custom' as const, formatter: price, minMove: step } } : {}
}

function nearestFills(fills: ReadonlyMap<number, readonly string[]>, scale: ITimeScaleApi<Time>, x: number) {
  const reach = MARK_REACH_REM * rootFontPixels()
  const away = (time: number) => Math.abs((scale.timeToCoordinate(time as Time) ?? Number.POSITIVE_INFINITY) - x)
  const near = [...fills].map(([time, lines]) => ({ lines, away: away(time) })).filter((each) => each.away <= reach)
  return near.toSorted((left, right) => left.away - right.away).at(0)?.lines
}

function tipAt(
  { point }: MouseEventParams<Time>,
  fills: ReadonlyMap<number, readonly string[]>,
  chart: IChartApi,
  box: HTMLElement,
): FillTipAt | null {
  const lines = point && nearestFills(fills, chart.timeScale(), point.x)
  if (!point || !lines) {
    return null
  }
  return { x: point.x, y: point.y, width: box.clientWidth, height: box.clientHeight, lines }
}

function crosshairLine(theme: ChartTheme) {
  return { color: theme.muted, labelBackgroundColor: theme.accent }
}

function chartOptions(theme: ChartTheme) {
  return {
    layout: {
      background: { color: TRANSPARENT },
      textColor: theme.muted,
      fontFamily: theme.mono,
      fontSize: TICK_REM * rootFontPixels(),
    },
    grid: { vertLines: { visible: false }, horzLines: { color: theme.grid } },
    crosshair: { vertLine: crosshairLine(theme), horzLine: crosshairLine(theme) },
    hoveredSeriesOnTop: false,
    rightPriceScale: { borderColor: theme.grid },
    timeScale: { timeVisible: true, secondsVisible: true, borderColor: theme.grid, lockVisibleTimeRangeOnResize: true },
  }
}

function firstOptions(theme: ChartTheme) {
  const options = chartOptions(theme)
  return { ...options, autoSize: true, timeScale: { ...options.timeScale, minBarSpacing: MIN_BAR_SPACING } }
}

function seriesOptions(theme: ChartTheme) {
  return { color: theme.series[0], lineWidth: LINE_WIDTH } as const
}

export function PriceChart({
  label,
  points,
  marks = NO_MARKS,
  price,
  step = 1,
  indicators = NO_LINES,
  band,
  zoomNote = ZOOM_IN,
  notes = NO_NOTES,
  reading = null,
}: {
  label: string
  points: LinePoint[]
  marks?: Mark[]
  price?: (value: number) => string
  step?: number
  indicators?: readonly IndicatorLine[]
  band?: Band | null
  zoomNote?: string | null
  notes?: readonly string[]
  reading?: string | null
}) {
  const node = useRef<HTMLDivElement>(null)
  const made = useRef<IChartApi | null>(null)
  const series = useRef<ISeriesApi<'Line'> | null>(null)
  const shade = useRef<ISeriesApi<'Histogram'> | null>(null)
  const arrows = useRef<ReturnType<typeof createMarkLayer> | null>(null)
  const layer = useRef<ReturnType<typeof createIndicatorLayer> | null>(null)
  const fills = useRef(NO_FILLS)
  const fitted = useRef<readonly LinePoint[] | null>(null)
  const [tip, setTip] = useState<FillTipAt | null>(null)
  const [crowded, setCrowded] = useState(false)
  const said = [crowded ? zoomNote : null, ...notes].filter((note) => note !== null)
  const hasWords = said.length > 0 || reading !== null
  const [lined, setLined] = useState(hasWords)
  if (hasWords && !lined) {
    setLined(true)
  }
  const theme = useChartTheme()
  const shaded = band !== undefined
  const times = useMemo(() => drawnTimes(points), [points])
  const shown = useMemo(() => placed(marks, times, false), [marks, times])
  useEffect(() => {
    const box = node.current
    if (!box) {
      return undefined
    }
    const chart = createChart(box, firstOptions(chartTheme()))
    if (shaded) {
      shade.current = chart.addSeries(HistogramSeries, { priceScaleId: '', lastValueVisible: false, priceLineVisible: false })
      shade.current.priceScale().applyOptions(WHOLE_HEIGHT)
    }
    series.current = chart.addSeries(LineSeries, formatOf(price, step))
    arrows.current = createMarkLayer(chart, series.current, setCrowded)
    layer.current = createIndicatorLayer(chart, box, chartTheme())
    chart.subscribeCrosshairMove((param) => setTip(tipAt(param, fills.current, chart, box)))
    made.current = chart
    return () => {
      chart.remove()
      made.current = null
      series.current = null
      shade.current = null
      arrows.current = null
      layer.current = null
      fitted.current = null
      setTip(null)
    }
  }, [shaded])
  useEffect(() => {
    series.current?.applyOptions(formatOf(price, step))
    series.current?.priceScale().applyOptions({ autoScale: true })
  }, [price, step, shaded])
  useEffect(() => {
    series.current?.setData(lineData(points))
    if (!sameTimes(fitted.current, points)) {
      made.current?.timeScale().fitContent()
    }
    fitted.current = points
  }, [points, shaded])
  useEffect(() => {
    shade.current?.setData(bandData(points, band))
  }, [points, band])
  useEffect(() => {
    layer.current?.draw(indicators, true)
  }, [indicators, shaded])
  useEffect(() => {
    fills.current = fillsAt(shown)
  }, [shown])
  useEffect(() => {
    made.current?.applyOptions(chartOptions(theme))
    series.current?.applyOptions(seriesOptions(theme))
    shade.current?.applyOptions({ color: theme.lossTint })
    arrows.current?.draw(markersOf(shown, theme))
    layer.current?.setTheme(theme)
  }, [shown, shaded, theme])
  return (
    <>
      <div className={styles.priceFrame}>
        <div ref={node} role="img" aria-label={label} className={styles.price} />
        {tip && !crowded && <FillTip at={tip} />}
      </div>
      {lined && (
        <p className={styles.underChart}>
          {reading && <span>{reading}</span>}
          <span role="status">
            {said.map((note) => (
              <span key={note}>{note}</span>
            ))}
          </span>
        </p>
      )}
    </>
  )
}
