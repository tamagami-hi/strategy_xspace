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
  ref,
}: {
  label: string
  points?: LinePoint[]
  bars?: Bar[]
  marks?: Mark[]
  ref?: Ref<PriceChartHandle>
}) {
  const node = useRef<HTMLDivElement>(null)
  const series = useRef<ISeriesApi<SeriesType> | null>(null)
  const markers = useRef<ISeriesMarkersPluginApi<Time> | null>(null)
  const candles = bars !== undefined
  useEffect(() => {
    if (!node.current) {
      return undefined
    }
    const made = createChart(node.current, options())
    series.current = candles ? made.addSeries(CandlestickSeries, {}) : made.addSeries(LineSeries, { lineWidth: 1 })
    markers.current = createSeriesMarkers(series.current, [])
    return () => {
      made.remove()
      series.current = null
      markers.current = null
    }
  }, [candles])
  useEffect(() => {
    series.current?.setData(bars ? bars.map(barDatum) : (points ?? []).map(lineDatum))
  }, [bars, points])
  useEffect(() => {
    markers.current?.setMarkers(marks.map(markerOf))
  }, [marks])
  useImperativeHandle(ref, () => ({
    append: (fresh) => fresh.forEach((point) => series.current?.update(lineDatum(point))),
  }))
  return <div ref={node} role="img" aria-label={label} className={styles.price} />
}
