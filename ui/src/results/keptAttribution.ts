import type { DayRow } from '../api/types'
import type { AnalysisItem, TableRow } from '../api/types/analyses'

export const KEPT_PARTS = ['theta', 'delta', 'gamma', 'vega', 'execution', 'residual', 'unread']
export const KEPT_SHARES = ['residual_share', 'coverage']
const PAISE_PER_RUPEE = 100
const RUPEES = '₹'
const RATIO = 'ratio'
const NO_ROWS = 'no trade was open on a kept day'
const NO_GROSS = 'the days read made nothing before charges'
const NO_READS = 'the market was not read'
const KEPT_METHOD = "the run's profit split, worked out once on its base view, kept to this view's days"

function numberOf(row: TableRow, name: string): number | null {
  const value = row[name]
  return typeof value === 'number' ? value : null
}

function dateOf(row: TableRow): string {
  return String(row.date).slice(0, 10)
}

export function keptRows(rows: TableRow[], days: DayRow[]): TableRow[] {
  const kept = new Set(days.filter((day) => day.kept).map((day) => day.date))
  return rows.filter((row) => kept.has(dateOf(row)))
}

function known(rows: TableRow[]): TableRow[] {
  return rows.filter((row) => row.unknown === null || row.unknown === undefined)
}

function reasons(rows: TableRow[]): Record<string, number> {
  const found: Record<string, number> = {}
  for (const row of rows) {
    if (typeof row.unknown === 'string') {
      found[row.unknown] = (found[row.unknown] ?? 0) + 1
    }
  }
  return found
}

function totalOf(rows: TableRow[], part: string, params: Record<string, unknown>): AnalysisItem {
  const values = rows.map((row) => numberOf(row, part))
  const read = values.filter((value): value is number => value !== null)
  const everyDay = rows.length > 0 && read.length === rows.length
  if (everyDay) {
    const value = read.reduce((sum, each) => sum + each, 0) / PAISE_PER_RUPEE
    return { value, n: read.length, unit: RUPEES, method: KEPT_METHOD, params }
  }
  const reason = rows.length === 0 ? NO_ROWS : `${rows.length - read.length} days are unknown`
  return { value: null, n: read.length, unit: RUPEES, method: KEPT_METHOD, params: { ...params, reason } }
}

function shareOf(rows: TableRow[], params: Record<string, unknown>): AnalysisItem {
  const read = known(rows)
  const gross = read.reduce((sum, row) => sum + Math.abs(numberOf(row, 'gross_pnl') ?? 0), 0)
  const left = read.reduce((sum, row) => sum + Math.abs(numberOf(row, 'residual') ?? 0), 0)
  const value = gross === 0 ? null : left / gross
  return { value, n: read.length, unit: RATIO, method: KEPT_METHOD, params: value === null ? { ...params, reason: NO_GROSS } : params }
}

function coverageOf(rows: TableRow[], params: Record<string, unknown>): AnalysisItem {
  const reads = rows.reduce((sum, row) => sum + (numberOf(row, 'reads') ?? 0), 0)
  const made = rows.reduce((sum, row) => sum + (numberOf(row, 'reads_unknown') ?? 0), reads)
  const value = made === 0 ? null : reads / made
  return { value, n: made, unit: RATIO, method: KEPT_METHOD, params: value === null ? { ...params, reason: NO_READS } : params }
}

export function keptItems(rows: TableRow[], days: DayRow[]): Record<string, AnalysisItem> {
  const kept = keptRows(rows, days)
  const unknown = reasons(kept)
  const params = Object.keys(unknown).length > 0 ? { unknown_days: unknown } : {}
  const items: Record<string, AnalysisItem> = {}
  for (const part of KEPT_PARTS) {
    items[`attribution.${part}`] = totalOf(kept, part, params)
  }
  items['attribution.residual_share'] = shareOf(kept, params)
  items['attribution.coverage'] = coverageOf(kept, params)
  return items
}
