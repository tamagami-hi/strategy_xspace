import type { BarRow, Gap, Instrument, SeriesReply, Timeframe } from '../api/types/replay'
import type { Bar, LinePoint } from '../charts/PriceChart'

const SECOND_MS = 1000
const MINUTE_MS = 60 * SECOND_MS
const PAISE_PER_RUPEE = 100
const VIX_KEY = ':INDIAVIX'
const TIMEFRAME_MINUTES: Record<Timeframe, number> = { '1m': 1, '3m': 3, '5m': 5, '15m': 15 }

function rupees(paise: number) {
  return paise / PAISE_PER_RUPEE
}

export function linePoint(ts: number, paise: number | null): LinePoint {
  return { ts, value: paise === null ? null : rupees(paise) }
}

function crosses(gaps: Gap[], from: number, to: number) {
  return gaps.some(([start, end]) => start < to && end > from)
}

export function withBreaks(points: LinePoint[], gaps: Gap[], after = Number.NEGATIVE_INFINITY) {
  let previous = after
  return points.flatMap((point) => {
    const opening = previous + SECOND_MS
    const broken = Number.isFinite(previous) && point.ts > opening && crosses(gaps, previous, point.ts)
    previous = point.ts
    return broken ? [{ ts: opening, value: null }, point] : [point]
  })
}

export function seriesLine(reply: SeriesReply, field: string, gaps: Gap[]) {
  const line = reply.rows.map((row) => linePoint(row.ts, row[field] ?? null))
  return withBreaks(line, [...gaps, ...reply.gaps])
}

export function splitAt(points: LinePoint[], ts: number): [LinePoint[], LinePoint[]] {
  const due = points.findIndex((point) => point.ts > ts)
  return due === -1 ? [points, []] : [points.slice(0, due), points.slice(due)]
}

export function barsShown(bars: BarRow[], timeframe: Timeframe, ts: number) {
  const span = TIMEFRAME_MINUTES[timeframe] * MINUTE_MS
  return bars.filter((bar) => bar.ts + span <= ts)
}

export function chartBar(bar: BarRow): Bar {
  return {
    ts: bar.ts,
    open: rupees(bar.open_paise),
    high: rupees(bar.high_paise),
    low: rupees(bar.low_paise),
    close: rupees(bar.close_paise),
  }
}

export function fieldOf({ kind, key }: Instrument) {
  if (kind !== 'IDX') {
    return 'ltp'
  }
  return key.endsWith(VIX_KEY) ? 'vix' : 'spot_price'
}
