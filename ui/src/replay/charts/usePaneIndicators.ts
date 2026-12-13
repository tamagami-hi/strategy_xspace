import { type RefObject, useEffect, useMemo, useRef } from 'react'
import { barVwap } from './barVwap'
import type { ReplaySession } from '../useReplaySession'
import type { Candle, LineAt } from './candles'
import type { DaySeries } from './daySeries'
import { type IndicatorKey, LADDER_FACTOR, VWAP_TITLE, closesOf, createIndicatorBook, servedOf, stampedOf } from './indicatorLines'
import { createMinuteTally, sessionOpen } from './minuteVwap'
import type { PaneChart } from './paneChart'
import type { ChartSource } from './source'
import { ATM, type StraddleAsked, useStraddleVwap } from './useStraddleVwap'
import { useVolume } from './useVolume'

export const NO_VOLUME = 'VWAP needs traded volume, and an index, India VIX and an IV have none: chart a CE, a PE, a straddle, a future or a stock for VWAP.'
export const ATM_VWAP_TITLE = "The ATM straddle's VWAP follows the ATM strike minute by minute, one total for the day"
export const NOT_NAMED = 'VWAP needs the security behind this line, and the app has not named it yet.'
export const FROM_MINUTES = ', worked from minute bars'
const NONE: readonly IndicatorKey[] = []

interface Drawn {
  chart: PaneChart | null
  key: string
  count: number
  generation: number
}

export interface ShownVwap {
  points: readonly LineAt[]
  failed: Error | null
  title?: string
}

interface PaneIndicators {
  chart: RefObject<PaneChart | null>
  session: ReplaySession
  source: ChartSource
  series: DaySeries | undefined
  candles: readonly Candle[]
  chosen: readonly IndicatorKey[] | undefined
  ladderFactor?: number
  drawn: string
  width: number
  position: number
}

function straddleOf(source: ChartSource): StraddleAsked | null {
  if (source.kind === 'straddle') {
    return source.strike
  }
  return source.kind === 'atm_straddle' ? ATM : null
}

function tradedOf(source: ChartSource, series: DaySeries | undefined) {
  if (source.kind === 'future') {
    return source.security.security_id
  }
  if (source.kind === 'security') {
    return source.security.kind === 'IDX' ? null : source.security.security_id
  }
  if (straddleOf(source) !== null) {
    return null
  }
  return series?.security ?? null
}

export type CandleDay = 'index' | 'stock'

function barsTraded(source: ChartSource, day: CandleDay) {
  if (source.kind === 'security') {
    return source.security.kind !== 'IDX'
  }
  const futures = source.kind === 'future' || source.kind === 'candle_future'
  return source.kind === 'ce' || source.kind === 'pe' || futures || (source.kind === 'spot' && day === 'stock')
}

function candleDayOf(session: ReplaySession): CandleDay | undefined {
  if (session.source !== 'candles') {
    return undefined
  }
  return session.chain === null && session.noChain === null ? 'stock' : 'index'
}

export function vwapUnavailable(source: ChartSource, series: DaySeries | undefined, candles?: CandleDay): string | null {
  if (straddleOf(source) !== null) {
    return null
  }
  if (candles !== undefined) {
    return barsTraded(source, candles) ? null : NO_VOLUME
  }
  if (tradedOf(source, series) !== null) {
    return null
  }
  return source.kind === 'ce' || source.kind === 'pe' ? NOT_NAMED : NO_VOLUME
}

export function usePaneIndicators({ chart, session, source, series, candles, chosen = NONE, ladderFactor = LADDER_FACTOR, drawn, width, position }: PaneIndicators) {
  const straddle = straddleOf(source)
  const candleDay = candleDayOf(session)
  const fromMinutes = candleDay !== undefined
  const traded = fromMinutes ? null : tradedOf(source, series)
  const reason = vwapUnavailable(source, series, candleDay)
  const wantsVwap = chosen.includes('vwap') && reason === null
  const volume = useVolume(session, wantsVwap ? traded : null)
  const served = useStraddleVwap(session, wantsVwap ? straddle : null)
  const tally = useRef(createMinuteTally())
  const book = useRef(createIndicatorBook())
  const last = useRef<Drawn>({ chart: null, key: '', count: 0, generation: 0 })
  const open = sessionOpen(session.date)

  const read = useMemo(() => {
    const volumes = wantsVwap && traded !== null ? volume.data : undefined
    const stamped = volumes && series ? stampedOf(candles, tally.current.read(series, volumes, open, position), volumes, width, position) : null
    const straddleLine = wantsVwap && straddle !== null && served.data ? servedOf(candles, served.data, width, position) : null
    const barLine = wantsVwap && fromMinutes && straddle === null && series ? servedOf(candles, barVwap(series), width, position) : null
    return book.current.read(chosen, { closes: closesOf(candles, series, width, position), vwap: straddleLine ?? barLine ?? stamped, waiting: wantsVwap && reason === null }, ladderFactor)
  }, [candles, series, position, chosen, ladderFactor, wantsVwap, reason, traded, straddle, volume.data, served.data, open, width, fromMinutes])

  useEffect(() => {
    const made = chart.current
    if (made === null) {
      return
    }
    const { lines, generation } = read
    const key = `${drawn} ${lines.map((line) => line.title).join(',')}`
    const before = last.current
    made.drawIndicators(lines, generation !== before.generation || before.chart !== made || before.key !== key || candles.length < before.count)
    last.current = { chart: made, key, count: candles.length, generation }
  }, [chart, read, drawn, candles.length])

  const points = read.lines.find((line) => line.title === VWAP_TITLE)?.points ?? []
  const failed = straddle === null ? (fromMinutes ? null : volume.error) : served.error
  const named = straddle === ATM ? ATM_VWAP_TITLE : fromMinutes ? (straddle === null ? 'VWAP' : "The straddle's VWAP") : null
  const titled = named === null ? {} : { title: fromMinutes ? `${named}${FROM_MINUTES}` : named }
  const shown: ShownVwap | null = wantsVwap && reason === null ? { points, failed, ...titled } : null
  return { unavailable: reason === null ? {} : { vwap: reason }, vwap: shown }
}
