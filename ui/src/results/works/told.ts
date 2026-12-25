import type { TableRow, TableValue } from '../../api/types/analyses'
import { wholeRupees } from '../summary/words'

export interface ToldRow {
  bucket: string
  trades: number | null
  average: number | null
  low: number | null
  high: number | null
  net: number | null
  holds: boolean | null
}

const COUNTS = ['positions', 'legs', 'count', 'days']

function numberAt(row: TableRow, ...names: string[]) {
  const found = names.map((name) => row[name]).find((value): value is number => typeof value === 'number')
  return found ?? null
}

function textAt(value: TableValue | undefined) {
  return typeof value === 'string' ? value : null
}

export function toldRows(rows: readonly TableRow[], breakdown?: string): ToldRow[] {
  return rows
    .filter((row) => breakdown === undefined || row.breakdown === breakdown)
    .map((row) => ({
      bucket: textAt(row.bucket) ?? textAt(row.label) ?? '',
      trades: numberAt(row, ...COUNTS),
      average: numberAt(row, 'mean_net_pnl'),
      low: numberAt(row, 'low', 'ci_low'),
      high: numberAt(row, 'high', 'ci_high'),
      net: numberAt(row, 'total_net_pnl', 'net_pnl'),
      holds: typeof row.sign_holds_in_halves === 'boolean' ? row.sign_holds_in_halves : null,
    }))
}

export function rangeText({ low, high }: Pick<ToldRow, 'low' | 'high'>) {
  return low === null || high === null ? 'too few to say' : `${wholeRupees(low)} to ${wholeRupees(high)}`
}

export function halvesText(holds: boolean | null) {
  return holds === null ? 'too few to say' : holds ? 'yes' : 'no'
}

