import { useMemo } from 'react'
import { istTime } from '../../format/time'
import type { ChartSource } from '../../replay/charts/source'
import { useDaySeries } from '../../replay/charts/useDaySeries'
import type { ReplaySession } from '../../replay/useReplaySession'
import { type LineFigures, lineFigures } from './figures'

export interface RealSpan {
  from: number
  to: number
  isWhole: boolean
}

const MINUTE_MS = 60_000
const SPOT: ChartSource = { kind: 'spot' }
const NOT_READ: ChartSource = { kind: 'strategy_mtm' }
const NOTHING_YET = 'The real day joins the table once the replay has gone on.'

export function realSpan({
  isWhole,
  start,
  minute,
  position,
  closes,
}: {
  isWhole: boolean
  start: number
  minute: number
  position: number
  closes: number
}): RealSpan | null {
  const from = isWhole ? minute : start
  const to = isWhole ? closes : Math.floor(Math.min(position, closes) / MINUTE_MS) * MINUTE_MS
  return to > from ? { from, to, isWhole } : null
}

export function realWords(span: RealSpan | null) {
  if (span === null) {
    return NOTHING_YET
  }
  const from = istTime(span.from)
  return span.isWhole
    ? `Real: the day itself from ${from} to the close, over the same minutes as the lines.`
    : `Real: the day itself from the start, ${from}, to ${istTime(span.to)}, where the replay stands.`
}

export function useRealDay(session: ReplaySession, strike: number | null, span: RealSpan | null) {
  const spot = useDaySeries(session, SPOT)
  const straddle = useDaySeries(session, strike === null || session.chain === null ? NOT_READ : { kind: 'straddle', strike })
  const [from, to] = [span?.from ?? null, span?.to ?? null]
  const figures = useMemo<LineFigures | null>(
    () => (from === null || to === null || spot.data === undefined ? null : lineFigures(spot.data, straddle.data ?? null, from, to)),
    [spot.data, straddle.data, from, to],
  )
  return { spot, straddle, figures }
}
