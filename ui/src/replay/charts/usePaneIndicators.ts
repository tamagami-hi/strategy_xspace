import { type RefObject, useEffect, useMemo, useRef } from 'react'
import { istTime } from '../../format/time'
import type { ReplaySession } from '../useReplaySession'
import { createVolumeTally } from './barVolume'
import type { Candle, LineAt } from './candles'
import type { DaySeries } from './daySeries'
import { type IndicatorKey, VWAP_TITLE, barsOf, closesOf, createIndicatorBook, servedOf } from './indicatorLines'
import type { PaneChart } from './paneChart'
import type { ChartSource } from './source'
import { type StraddleSource, useStraddleVwap } from './useStraddleVwap'
import { useVolume } from './useVolume'

export const NO_VOLUME = 'VWAP needs traded volume, and an index, India VIX and an IV have none: chart a CE, a PE, a straddle, a future or a stock for VWAP.'
const LEGS_ADDED = "A straddle's VWAP is its CE's VWAP plus its PE's, each as its own chart draws it"
export const STRADDLE_VWAP = `${LEGS_ADDED}.`
export const NOT_NAMED = 'VWAP needs the security behind this line, and the app has not named it yet.'
const NONE: readonly IndicatorKey[] = []

export function atmVwapNote(sessionStart: number) {
  return `${LEGS_ADDED}, for the strike that is ATM at each candle, each from ${istTime(sessionStart)}.`
}

interface Drawn {
  chart: PaneChart | null
  key: string
  count: number
  generation: number
}

export interface ShownVwap {
  points: readonly LineAt[]
  failed: Error | null
}

interface PaneIndicators {
  chart: RefObject<PaneChart | null>
  session: ReplaySession
  source: ChartSource
  series: DaySeries | undefined
  candles: readonly Candle[]
  chosen: readonly IndicatorKey[] | undefined
  drawn: string
  width: number
  origin: number
  position: number
}

function straddleOf(source: ChartSource): StraddleSource | null {
  if (source.kind === 'straddle') {
    return { kind: 'straddle', strike: source.strike }
  }
  return source.kind === 'atm_straddle' ? { kind: 'atm_straddle' } : null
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

export function vwapUnavailable(source: ChartSource, series: DaySeries | undefined): string | null {
  if (straddleOf(source) !== null || tradedOf(source, series) !== null) {
    return null
  }
  return source.kind === 'ce' || source.kind === 'pe' ? NOT_NAMED : NO_VOLUME
}

export function vwapNote(source: ChartSource, origin: number): string | null {
  if (source.kind === 'straddle') {
    return STRADDLE_VWAP
  }
  return source.kind === 'atm_straddle' ? atmVwapNote(origin) : null
}

export function usePaneIndicators({ chart, session, source, series, candles, chosen = NONE, drawn, width, origin, position }: PaneIndicators) {
  const wantsVwap = chosen.includes('vwap')
  const straddle = straddleOf(source)
  const isStraddle = straddle !== null
  const traded = tradedOf(source, series)
  const volume = useVolume(session, wantsVwap ? traded : null)
  const vwap = useStraddleVwap(session, wantsVwap ? straddle : null, width)
  const tally = useRef(createVolumeTally())
  const book = useRef(createIndicatorBook())
  const last = useRef<Drawn>({ chart: null, key: '', count: 0, generation: 0 })

  const read = useMemo(() => {
    const volumes = wantsVwap && traded !== null ? volume.data : undefined
    const bars = volumes ? barsOf(candles, tally.current.read(volumes, origin, width, position), volumes, origin, width) : null
    const served = wantsVwap && isStraddle && vwap.data ? servedOf(candles, vwap.data, width, position) : null
    return book.current.read(chosen, { closes: closesOf(candles, series, width, position), bars, served })
  }, [candles, series, position, chosen, wantsVwap, traded, isStraddle, volume.data, vwap.data, origin, width])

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

  const reason = vwapUnavailable(source, series)
  const note = vwapNote(source, origin)
  const points = read.lines.find((line) => line.title === VWAP_TITLE)?.points ?? []
  const failed = isStraddle ? vwap.error : volume.error
  const shown: ShownVwap | null = wantsVwap && reason === null ? { points, failed } : null
  return { unavailable: reason === null ? {} : { vwap: reason }, notes: note === null ? {} : { vwap: note }, vwap: shown }
}
