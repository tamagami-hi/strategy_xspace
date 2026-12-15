import {
  type IChartApi,
  type ISeriesApi,
  type ISeriesMarkersPluginApi,
  type ITimeScaleApi,
  LineSeries,
  type MouseEventParams,
  type Time,
  createChart,
  createSeriesMarkers,
} from 'lightweight-charts'
import { useEffect, useMemo, useRef, useState } from 'react'
import { createIndicatorLayer } from '../replay/charts/indicatorLayer'
import type { IndicatorLine } from '../replay/charts/indicatorLines'
import styles from '../styles/components.module.css'
import { type ChartTheme, chartTheme, useChartTheme } from './chartTheme'
import { chartTime } from './chartTime'
import { FillTip, type FillTipAt } from './FillTip'
import { type Mark, fillsAt, markersOf, placed, tipLines } from './fillMarks'
import { rootFontPixels } from './figures'

const NO_MARKS: Mark[] = []
const NO_LINES: readonly IndicatorLine[] = []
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

function seriesOptions(theme: ChartTheme) {
  return { color: theme.series[0], lineWidth: LINE_WIDTH } as const
}

export function PriceChart({
  label,
  points,
  marks = NO_MARKS,
  price,
  indicators = NO_LINES,
}: {
  label: string
  points: LinePoint[]
  marks?: Mark[]
  price?: (value: number) => string
  indicators?: readonly IndicatorLine[]
}) {
  const node = useRef<HTMLDivElement>(null)
  const made = useRef<IChartApi | null>(null)
  const series = useRef<ISeriesApi<'Line'> | null>(null)
  const markers = useRef<ISeriesMarkersPluginApi<Time> | null>(null)
  const layer = useRef<ReturnType<typeof createIndicatorLayer> | null>(null)
  const fills = useRef(NO_FILLS)
  const [tip, setTip] = useState<FillTipAt | null>(null)
  const theme = useChartTheme()
  const times = useMemo(() => drawnTimes(points), [points])
  const shown = useMemo(() => placed(marks, times, false), [marks, times])
  useEffect(() => {
    const box = node.current
    if (!box) {
      return undefined
    }
    const chart = createChart(box, firstOptions(chartTheme()))
    const format = price ? { priceFormat: { type: 'custom' as const, formatter: price, minMove: 1 } } : {}
    series.current = chart.addSeries(LineSeries, format)
    markers.current = createSeriesMarkers(series.current, [])
    layer.current = createIndicatorLayer(chart, box, chartTheme())
    chart.subscribeCrosshairMove((param) => setTip(tipAt(param, fills.current, chart, box)))
    made.current = chart
    return () => {
      chart.remove()
      made.current = null
      series.current = null
      markers.current = null
      layer.current = null
      setTip(null)
    }
  }, [price])
  useEffect(() => {
    series.current?.setData(lineData(points))
    made.current?.timeScale().fitContent()
  }, [points])
  useEffect(() => {
    layer.current?.draw(indicators, true)
  }, [indicators, price])
  useEffect(() => {
    fills.current = fillsAt(shown)
  }, [shown])
  useEffect(() => {
    made.current?.applyOptions(chartOptions(theme))
    series.current?.applyOptions(seriesOptions(theme))
    markers.current?.setMarkers(markersOf(shown, theme))
    layer.current?.setTheme(theme)
  }, [shown, price, theme])
  return (
    <div className={styles.priceFrame}>
      <div ref={node} role="img" aria-label={label} className={styles.price} />
      {tip && <FillTip at={tip} />}
    </div>
  )
}
