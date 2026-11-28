import { type RefObject, useEffect, useMemo, useRef } from 'react'
import type { ReplaySession } from '../useReplaySession'
import type { Candle, LineAt } from './candles'
import type { DaySeries } from './daySeries'
import { type IndicatorKey, VWAP_TITLE, closesOf, createIndicatorBook, servedOf, stampedOf } from './indicatorLines'
import { createMinuteTally, sessionOpen } from './minuteVwap'
import type { PaneChart } from './paneChart'
import type { ChartSource } from './source'
import { ATM, type StraddleAsked, useStraddleVwap } from './useStraddleVwap'
import { useVolume } from './useVolume'

export const NO_VOLUME = 'VWAP needs traded volume, and an index, India VIX and an IV have none: chart a CE, a PE, a straddle, a future or a stock for VWAP.'
const EACH_CANDLE =
  'The first minute, and a minute whose volume is missing or fell, weighs nothing. Each candle shows the VWAP of the last minute finished by its end, the same at every timeframe.'
export const MINUTE_VWAP = `VWAP adds up the day's one-minute bars from 09:15: each minute's last price, weighted by the volume traded in that minute. ${EACH_CANDLE}`
export const STRADDLE_VWAP = `A straddle's VWAP adds up the day's one-minute bars from 09:15: each minute's CE plus PE at its last second with both priced, weighted by the smaller of the two legs' volume traded in that minute. ${EACH_CANDLE}`
export const ATM_VWAP_TITLE = "The ATM straddle's VWAP follows the ATM strike minute by minute, one total for the day"
export const NOT_NAMED = 'VWAP needs the security behind this line, and the app has not named it yet.'
const NONE: readonly IndicatorKey[] = []

export function atmVwapNote() {
  return `${STRADDLE_VWAP} On the ATM straddle each minute is the strike ATM at its last priced second, and one total carries on through every change of strike.`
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
  title?: string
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

export function vwapUnavailable(source: ChartSource, series: DaySeries | undefined): string | null {
  if (straddleOf(source) !== null || tradedOf(source, series) !== null) {
    return null
  }
  return source.kind === 'ce' || source.kind === 'pe' ? NOT_NAMED : NO_VOLUME
}

export function vwapNote(source: ChartSource): string {
  if (source.kind === 'straddle') {
    return STRADDLE_VWAP
  }
  return source.kind === 'atm_straddle' ? atmVwapNote() : MINUTE_VWAP
}

export function usePaneIndicators({ chart, session, source, series, candles, chosen = NONE, drawn, width, position }: PaneIndicators) {
  const wantsVwap = chosen.includes('vwap')
  const straddle = straddleOf(source)
  const traded = tradedOf(source, series)
  const reason = vwapUnavailable(source, series)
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
    return book.current.read(chosen, { closes: closesOf(candles, series, width, position), vwap: straddleLine ?? stamped, waiting: wantsVwap && reason === null })
  }, [candles, series, position, chosen, wantsVwap, reason, traded, straddle, volume.data, served.data, open, width])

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
  const failed = straddle === null ? volume.error : served.error
  const titled = straddle === ATM ? { title: ATM_VWAP_TITLE } : {}
  const shown: ShownVwap | null = wantsVwap && reason === null ? { points, failed, ...titled } : null
  return { unavailable: reason === null ? {} : { vwap: reason }, notes: reason === null ? { vwap: vwapNote(source) } : {}, vwap: shown }
}
