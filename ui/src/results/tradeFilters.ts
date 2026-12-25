import { type TradeFilters, chosenDte } from '../api/queries/results'
import type { DayRow, EventRow, TradeRow } from '../api/types'
import { eventName } from '../format/events'
import { reasonName } from '../format/reasons'
import { istDateTime } from '../format/time'

const WHY_LEAD_MS = 60_000
const MOST_CHIP_DTE = 6

export const EXIT_REASONS = ['stop_loss', 'target', 'trail', 'time_exit', 'overall_sl', 're_entry', 'expiry', 'signal', 'entry_cancelled']

export function tradesPlace(run: string, view: string) {
  return `run:${run}:${view}:trades`
}

export function dteFilter(dte: string): Partial<TradeFilters> {
  return Number(dte) <= MOST_CHIP_DTE ? { dte: [Number(dte)] } : { moreDte: dte }
}

export type KeptDays = { dte: number[] | null; weekdays: string[] | null; excluded_dates: string[] | null }

function outside(filters: TradeFilters, date: string) {
  const month = filters.month !== '' && !date.startsWith(filters.month)
  const early = filters.from !== '' && date < filters.from
  const late = filters.to !== '' && date > filters.to
  return month || early || late
}

export function dayFilters(filters: TradeFilters, days: Pick<DayRow, 'date'>[]): KeptDays | null {
  const dte = chosenDte(filters)
  const dated = filters.month !== '' || filters.from !== '' || filters.to !== ''
  if (dte.length === 0 && filters.weekdays.length === 0 && !dated) {
    return null
  }
  return {
    dte: dte.length > 0 ? dte : null,
    weekdays: filters.weekdays.length > 0 ? filters.weekdays : null,
    excluded_dates: dated ? days.filter((day) => outside(filters, day.date)).map((day) => day.date) : null,
  }
}

function reasonOf(detail: unknown) {
  if (typeof detail !== 'object' || detail === null) {
    return null
  }
  const { reason, on } = detail as { reason?: unknown; on?: unknown }
  const named = reason ?? on
  return typeof named === 'string' ? named : null
}

function tradedAt(detail: unknown) {
  const ts = typeof detail === 'object' && detail !== null ? (detail as { traded_ts?: unknown }).traded_ts : undefined
  return typeof ts === 'number' ? `, of ${istDateTime(ts)}` : ''
}

function belongs(event: EventRow, trade: TradeRow) {
  const sameLeg = event.leg === trade.leg
  const sameSecurity = event.key === null || event.key === trade.key
  const last = trade.exit_ts ?? Number.POSITIVE_INFINITY
  return sameLeg && sameSecurity && event.ts >= trade.entry_ts - WHY_LEAD_MS && event.ts <= last
}

export function whyOf(trade: TradeRow, events: EventRow[]) {
  return events
    .filter((event) => belongs(event, trade))
    .map((event) => {
      const reason = reasonOf(event.detail)
      const name = eventName(event.kind)
      return reason === null ? `${name}${tradedAt(event.detail)}` : `${name}: ${reasonName(reason)}`
    })
    .join('; ')
}

export function monthsOf(from: string, to: string) {
  const months: string[] = []
  const last = to.slice(0, 7)
  let [year, month] = from.slice(0, 7).split('-').map(Number)
  for (let at = from.slice(0, 7); at <= last; at = `${year}-${String(month).padStart(2, '0')}`) {
    months.push(at)
    year += month === 12 ? 1 : 0
    month = month === 12 ? 1 : month + 1
  }
  return months
}
