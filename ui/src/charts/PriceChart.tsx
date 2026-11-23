import {
  CandlestickSeries,
  type IChartApi,
  type ISeriesApi,
  type ISeriesMarkersPluginApi,
  type ITimeScaleApi,
  LineSeries,
  type MouseEventParams,
  type SeriesType,
  type Time,
  createChart,
  createSeriesMarkers,
} from 'lightweight-charts'
import { type Ref, useEffect, useImperativeHandle, useMemo, useRef, useState } from 'react'
import styles from '../styles/components.module.css'
import { type ChartTheme, chartTheme, useChartTheme } from './chartTheme'
import { chartTime } from './chartTime'
import { FillTip, type FillTipAt } from './FillTip'
import { type Mark, fillsAt, markersOf, placed, tipLines } from './fillMarks'
import { rootFontPixels } from './figures'

const NO_MARKS: Mark[] = []
const NO_FILLS: ReadonlyMap<number, readonly string[]> = new Map()
const TRANSPARENT = 'transparent'
const TICK_REM = 0.75
const MARK_REACH_REM = 0.75
const LINE_WIDTH = 2
const MIN_BAR_SPACING = 0.0001

export interface LinePoint {
  ts: number
  value: number | null
}

export interface Bar {
  ts: number
  open: number
  high: number
  low: number
  close: number
}

export interface PriceChartHandle {
  append: (points: LinePoint[]) => void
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

function barDatum({ ts, open, high, low, close }: Bar) {
  return { time: chartTime(ts), open, high, low, close }
}

function drawnTimes(bars: Bar[] | undefined, points: LinePoint[] | undefined): number[] {
  if (bars) {
    return bars.map((bar) => chartTime(bar.ts))
  }
  return (points ?? []).filter((point) => point.value !== null).map((point) => chartTime(point.ts))
}

function fitWidth(chart: IChartApi, live: boolean, count: number, spacing: number) {
  const scale = chart.timeScale()
  if (live && count * spacing < scale.width()) {
    scale.applyOptions({ barSpacing: spacing })
    return
  }
  scale.fitContent()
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
  return { x: point.x, y: point.y, width: box.clientWidth, height: box.clientHeight, lines: tipLines(lines) }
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
    rightPriceScale: { borderColor: theme.grid },
    timeScale: { timeVisible: true, secondsVisible: true, borderColor: theme.grid, lockVisibleTimeRangeOnResize: true },
  }
}

function firstOptions(theme: ChartTheme) {
  const options = chartOptions(theme)
  return { ...options, autoSize: true, timeScale: { ...options.timeScale, minBarSpacing: MIN_BAR_SPACING } }
}

function seriesOptions(candles: boolean, theme: ChartTheme) {
  return candles
    ? { upColor: theme.gain, downColor: theme.loss, wickUpColor: theme.gain, wickDownColor: theme.loss, borderVisible: false }
    : { color: theme.series[0], lineWidth: LINE_WIDTH }
}

export function PriceChart({
  label,
  points,
  bars,
  marks = NO_MARKS,
  price,
  ref,
}: {
  label: string
  points?: LinePoint[]
  bars?: Bar[]
  marks?: Mark[]
  price?: (value: number) => string
  ref?: Ref<PriceChartHandle>
}) {
  const node = useRef<HTMLDivElement>(null)
  const made = useRef<IChartApi | null>(null)
  const series = useRef<ISeriesApi<SeriesType> | null>(null)
  const markers = useRef<ISeriesMarkersPluginApi<Time> | null>(null)
  const last = useRef<LinePoint | null>(null)
  const spacing = useRef(0)
  const fills = useRef(NO_FILLS)
  const [tip, setTip] = useState<FillTipAt | null>(null)
  const candles = bars !== undefined
  const live = ref !== undefined
  const theme = useChartTheme()
  const times = useMemo(() => drawnTimes(bars, points), [bars, points])
  const shown = useMemo(() => placed(marks, times, candles), [marks, times, candles])
  useEffect(() => {
    const box = node.current
    if (!box) {
      return undefined
    }
    const chart = createChart(box, firstOptions(chartTheme()))
    const format = price ? { priceFormat: { type: 'custom' as const, formatter: price, minMove: 1 } } : {}
    series.current = candles ? chart.addSeries(CandlestickSeries, format) : chart.addSeries(LineSeries, format)
    markers.current = createSeriesMarkers(series.current, [])
    spacing.current = chart.timeScale().options().barSpacing
    chart.subscribeCrosshairMove((param) => setTip(tipAt(param, fills.current, chart, box)))
    made.current = chart
    return () => {
      chart.remove()
      made.current = null
      series.current = null
      markers.current = null
      setTip(null)
    }
  }, [candles, price])
  useEffect(() => {
    if (!made.current || !series.current) {
      return
    }
    const data = bars ? bars.map(barDatum) : lineData(points ?? [])
    series.current.setData(data)
    fitWidth(made.current, live, data.length, spacing.current)
    last.current = points?.at(-1) ?? null
  }, [bars, points, live])
  useEffect(() => {
    fills.current = fillsAt(shown)
  }, [shown])
  useEffect(() => {
    made.current?.applyOptions(chartOptions(theme))
    series.current?.applyOptions(seriesOptions(candles, theme))
    markers.current?.setMarkers(markersOf(shown, theme))
  }, [candles, shown, price, theme])
  useImperativeHandle(ref, () => ({
    append: (fresh) =>
      fresh.forEach((point) => {
        if (point.value === null && last.current?.value !== null && last.current) {
          series.current?.update(hidesNextSegment(last.current))
        }
        series.current?.update(lineDatum(point))
        last.current = point
      }),
  }))
  return (
    <div className={styles.priceFrame}>
      <div ref={node} role="img" aria-label={label} className={styles.price} />
      {tip && <FillTip at={tip} />}
    </div>
  )
}
