import { type RefObject, useEffect, useMemo, useRef } from 'react'
import type { ReplaySession } from '../useReplaySession'
import { createVolumeTally } from './barVolume'
import type { Candle, LineAt } from './candles'
import { type DaySeries, reachedBy } from './daySeries'
import { type IndicatorKey, VWAP_TITLE, barsOf, closesOf, createIndicatorBook, servedOf } from './indicatorLines'
import type { PaneChart } from './paneChart'
import type { ChartSource } from './source'
import { useStraddleVwap } from './useStraddleVwap'
import { useVolume } from './useVolume'

export const NO_VOLUME = 'VWAP needs traded volume, and an index, India VIX and an IV have none: chart a CE, a PE, a straddle, a future or a stock for VWAP.'
const LEGS_ADDED = "A straddle's VWAP is its CE's VWAP plus its PE's, each as its own chart draws it"
export const STRADDLE_VWAP = `${LEGS_ADDED}.`
export const NOT_NAMED = 'VWAP needs the security behind this line, and the app has not named it yet.'
const NONE: readonly IndicatorKey[] = []

export function atmVwapNote() {
  return `${STRADDLE_VWAP} The ATM straddle draws the VWAP of the strike ATM at the replay's second, over the whole day as that strike's own chart draws it, and draws it again when that strike changes.`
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
  at?: number | null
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

function isStraddleOf(source: ChartSource) {
  return source.kind === 'straddle' || source.kind === 'atm_straddle'
}

function atmStrikeAt(series: DaySeries | undefined, position: number) {
  return series?.strike?.[reachedBy(series.ts, position) - 1] ?? null
}

function vwapStrikeOf(source: ChartSource, series: DaySeries | undefined, position: number) {
  if (source.kind === 'straddle') {
    return source.strike
  }
  return source.kind === 'atm_straddle' ? atmStrikeAt(series, position) : null
}

function tradedOf(source: ChartSource, series: DaySeries | undefined) {
  if (source.kind === 'future') {
    return source.security.security_id
  }
  if (source.kind === 'security') {
    return source.security.kind === 'IDX' ? null : source.security.security_id
  }
  if (isStraddleOf(source)) {
    return null
  }
  return series?.security ?? null
}

export function vwapUnavailable(source: ChartSource, series: DaySeries | undefined): string | null {
  if (isStraddleOf(source) || tradedOf(source, series) !== null) {
    return null
  }
  return source.kind === 'ce' || source.kind === 'pe' ? NOT_NAMED : NO_VOLUME
}

export function vwapNote(source: ChartSource): string | null {
  if (source.kind === 'straddle') {
    return STRADDLE_VWAP
  }
  return source.kind === 'atm_straddle' ? atmVwapNote() : null
}

export function usePaneIndicators({ chart, session, source, series, candles, chosen = NONE, drawn, width, origin, position }: PaneIndicators) {
  const wantsVwap = chosen.includes('vwap')
  const isStraddle = isStraddleOf(source)
  const strike = vwapStrikeOf(source, series, position)
  const traded = tradedOf(source, series)
  const available = vwapUnavailable(source, series) === null
  const volume = useVolume(session, wantsVwap ? traded : null)
  const vwap = useStraddleVwap(session, wantsVwap ? strike : null, width)
  const tally = useRef(createVolumeTally())
  const book = useRef(createIndicatorBook())
  const last = useRef<Drawn>({ chart: null, key: '', count: 0, generation: 0 })

  const read = useMemo(() => {
    const volumes = wantsVwap && traded !== null ? volume.data : undefined
    const bars = volumes ? barsOf(candles, tally.current.read(volumes, origin, width, position), volumes, origin, width) : null
    const served = wantsVwap && isStraddle && vwap.data ? servedOf(candles, vwap.data, width, position) : null
    return book.current.read(chosen, { closes: closesOf(candles, series, width, position), bars, served, waiting: wantsVwap && available })
  }, [candles, series, position, chosen, wantsVwap, available, traded, isStraddle, volume.data, vwap.data, origin, width])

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
  const note = vwapNote(source)
  const points = read.lines.find((line) => line.title === VWAP_TITLE)?.points ?? []
  const failed = isStraddle ? vwap.error : volume.error
  const at = source.kind === 'atm_straddle' ? { at: strike } : {}
  const shown: ShownVwap | null = wantsVwap && reason === null ? { points, failed, ...at } : null
  return { unavailable: reason === null ? {} : { vwap: reason }, notes: note === null ? {} : { vwap: note }, vwap: shown }
}
