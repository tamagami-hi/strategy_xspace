import {
  CandlestickSeries,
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

export const IST_SHIFT_S = 19_800
const NO_MARKS: Mark[] = []
const TRANSPARENT = 'transparent'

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

function markerOf({ ts, text, side }: Mark): SeriesMarker<Time> {
  const sold = side === 'sell'
  return {
    time: chartTime(ts),
    text,
    position: sold ? 'aboveBar' : 'belowBar',
    shape: sold ? 'arrowDown' : 'arrowUp',
    color: colour(sold ? '--color-problem' : '--color-gain'),
  }
}

function colour(token: string) {
  return getComputedStyle(document.documentElement).getPropertyValue(token).trim()
}

function options() {
  return {
    autoSize: true,
    layout: { background: { color: 'transparent' }, textColor: colour('--color-text') },
    grid: { vertLines: { visible: false }, horzLines: { color: colour('--color-border') } },
    timeScale: { timeVisible: true, secondsVisible: true },
  }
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
  const series = useRef<ISeriesApi<SeriesType> | null>(null)
  const markers = useRef<ISeriesMarkersPluginApi<Time> | null>(null)
  const last = useRef<LinePoint | null>(null)
  const candles = bars !== undefined
  useEffect(() => {
    if (!node.current) {
      return undefined
    }
    const made = createChart(node.current, options())
    const format = price ? { priceFormat: { type: 'custom' as const, formatter: price, minMove: 1 } } : {}
    series.current = candles ? made.addSeries(CandlestickSeries, format) : made.addSeries(LineSeries, { lineWidth: 1, ...format })
    markers.current = createSeriesMarkers(series.current, [])
    return () => {
      made.remove()
      series.current = null
      markers.current = null
    }
  }, [candles, price])
  useEffect(() => {
    series.current?.setData(bars ? bars.map(barDatum) : lineData(points ?? []))
    last.current = points?.at(-1) ?? null
  }, [bars, points])
  useEffect(() => {
    markers.current?.setMarkers(marks.map(markerOf))
  }, [marks])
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
