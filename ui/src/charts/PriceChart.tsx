import {
  CandlestickSeries,
  type IChartApi,
  type ISeriesApi,
  type ISeriesMarkersPluginApi,
  LineSeries,
  type SeriesMarker,
  type SeriesType,
  type Time,
  type UTCTimestamp,
  createChart,
  createSeriesMarkers,
} from 'lightweight-charts'
import { type Ref, useEffect, useImperativeHandle, useRef } from 'react'
import styles from '../styles/components.module.css'
import { type ChartTheme, chartTheme, useChartTheme } from './chartTheme'
import { rootFontPixels } from './figures'

export const IST_SHIFT_S = 19_800
const NO_MARKS: Mark[] = []
const TRANSPARENT = 'transparent'
const TICK_REM = 0.75
const LINE_WIDTH = 2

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

export interface Mark {
  ts: number
  text: string
  side: 'buy' | 'sell'
}

export interface PriceChartHandle {
  append: (points: LinePoint[]) => void
}

export function chartTime(ts: number) {
  return (Math.floor(ts / 1000) + IST_SHIFT_S) as UTCTimestamp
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

function markerOf({ ts, text, side }: Mark, theme: ChartTheme): SeriesMarker<Time> {
  const sold = side === 'sell'
  return {
    time: chartTime(ts),
    text,
    position: sold ? 'aboveBar' : 'belowBar',
    shape: sold ? 'arrowDown' : 'arrowUp',
    color: sold ? theme.lossInk : theme.gainInk,
  }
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
    timeScale: { timeVisible: true, secondsVisible: true, borderColor: theme.grid },
  }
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
  const candles = bars !== undefined
  const theme = useChartTheme()
  useEffect(() => {
    if (!node.current) {
      return undefined
    }
    const chart = createChart(node.current, { autoSize: true, ...chartOptions(chartTheme()) })
    const format = price ? { priceFormat: { type: 'custom' as const, formatter: price, minMove: 1 } } : {}
    series.current = candles ? chart.addSeries(CandlestickSeries, format) : chart.addSeries(LineSeries, format)
    markers.current = createSeriesMarkers(series.current, [])
    made.current = chart
    return () => {
      chart.remove()
      made.current = null
      series.current = null
      markers.current = null
    }
  }, [candles, price])
  useEffect(() => {
    series.current?.setData(bars ? bars.map(barDatum) : lineData(points ?? []))
    last.current = points?.at(-1) ?? null
  }, [bars, points])
  useEffect(() => {
    made.current?.applyOptions(chartOptions(theme))
    series.current?.applyOptions(seriesOptions(candles, theme))
    markers.current?.setMarkers(marks.map((mark) => markerOf(mark, theme)))
  }, [candles, marks, price, theme])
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
  return <div ref={node} role="img" aria-label={label} className={styles.price} />
}
