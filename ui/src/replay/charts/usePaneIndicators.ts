import { type RefObject, useEffect, useMemo, useRef } from 'react'
import type { ReplaySession } from '../useReplaySession'
import { bucketVolumes, sessionVwap } from './barVolume'
import type { Candle } from './candles'
import type { DaySeries } from './daySeries'
import { type IndicatorKey, closesOf, indicatorLines } from './indicatorLines'
import type { PaneChart } from './paneChart'
import type { ChartSource } from './source'
import { useVolume } from './useVolume'

export const NO_VOLUME = "VWAP needs one traded security's volume, and an index, India VIX, a straddle and an IV have none: chart a CE, a PE, a future or a stock for VWAP."
export const NOT_NAMED = 'VWAP needs the security behind this line, and the app has not named it yet.'
const NONE: readonly IndicatorKey[] = []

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

function tradedOf(source: ChartSource, series: DaySeries | undefined) {
  if (source.kind === 'future') {
    return source.security.security_id
  }
  if (source.kind === 'security') {
    return source.security.kind === 'IDX' ? null : source.security.security_id
  }
  return series?.security ?? null
}

export function vwapUnavailable(source: ChartSource, series: DaySeries | undefined): string | null {
  if (tradedOf(source, series) !== null) {
    return null
  }
  return source.kind === 'ce' || source.kind === 'pe' ? NOT_NAMED : NO_VOLUME
}

export function usePaneIndicators({ chart, session, source, series, candles, chosen = NONE, drawn, width, origin, position }: PaneIndicators) {
  const traded = tradedOf(source, series)
  const wantsVwap = chosen.includes('vwap') && traded !== null
  const volume = useVolume(session, wantsVwap ? traded : null)
  const volumes = useMemo(() => (volume.data ? bucketVolumes(volume.data, origin, width, position) : null), [volume.data, origin, width, position])
  const last = useRef<{ chart: PaneChart | null; key: string; count: number }>({ chart: null, key: '', count: 0 })

  useEffect(() => {
    const made = chart.current
    if (made === null) {
      return
    }
    const vwap = wantsVwap && volumes !== null ? sessionVwap(candles, volumes, origin, width) : null
    const lines = indicatorLines(candles, closesOf(candles, series, width, position), chosen, vwap)
    const key = `${drawn} ${lines.map((line) => line.title).join(',')}`
    const before = last.current
    made.drawIndicators(lines, before.chart !== made || before.key !== key || candles.length < before.count)
    last.current = { chart: made, key, count: candles.length }
  }, [chart, candles, series, position, chosen, wantsVwap, volumes, origin, width, drawn])

  const reason = vwapUnavailable(source, series)
  return reason === null ? {} : { vwap: reason }
}
