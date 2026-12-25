import type { TableRow, TableValue } from '../../api/types/analyses'
import { countText, partOf } from '../../format/counts'
import { UNKNOWN } from '../../format/unknown'
import { wholeRupees } from '../summary/words'

export interface ToldRow {
  bucket: string
  trades: number | null
  lacking: number
  average: number | null
  low: number | null
  high: number | null
  net: number | null
  holds: boolean | null
}

export interface ToldTable {
  rows: ToldRow[]
  ranged: boolean
  halved: boolean
  counted: string | null
}

const LOWS = ['low', 'ci_low']
const HIGHS = ['high', 'ci_high']
const LACKING = 'unknown'
const HOLDS = 'sign_holds_in_halves'
const TOO_FEW = 'too few to say'
const COUNTS = ['positions', 'legs', 'count', 'days']

function numberAt(row: TableRow, ...names: string[]) {
  const found = names.map((name) => row[name]).find((value): value is number => typeof value === 'number')
  return found ?? null
}

function textAt(value: TableValue | undefined) {
  return typeof value === 'string' ? value : null
}

function toldRow(row: TableRow): ToldRow {
  const lacking = numberAt(row, LACKING) ?? 0
  const known = numberAt(row, ...COUNTS)
  const holds = row[HOLDS]
  return {
    bucket: textAt(row.bucket) ?? textAt(row.label) ?? '',
    trades: known === null ? null : known + lacking,
    lacking,
    average: numberAt(row, 'mean_net_pnl'),
    low: numberAt(row, ...LOWS),
    high: numberAt(row, ...HIGHS),
    net: numberAt(row, 'total_net_pnl', 'net_pnl'),
    holds: typeof holds === 'boolean' ? holds : null,
  }
}

export function toldTable(rows: readonly TableRow[], breakdown?: string): ToldTable {
  const asked = rows.filter((row) => breakdown === undefined || row.breakdown === breakdown)
  const has = (names: readonly string[]) => asked.some((row) => names.some((name) => name in row))
  return { rows: asked.map(toldRow), ranged: has(LOWS), halved: has([HOLDS]), counted: textAt(asked.at(0)?.counted) }
}

function noneText({ average, lacking }: ToldRow) {
  return average === null && lacking > 0 ? UNKNOWN : TOO_FEW
}

export function rangeText(row: ToldRow) {
  const { low, high } = row
  return low === null || high === null ? noneText(row) : `${wholeRupees(low)} to ${wholeRupees(high)}`
}

export function halvesText(row: ToldRow) {
  return row.holds === null ? noneText(row) : row.holds ? 'yes' : 'no'
}

export function averagedOver({ trades, lacking, average }: ToldRow) {
  return trades === null || lacking === 0 || average === null ? null : `of the ${countText(trades - lacking)} with a known profit`
}

export function lackingText({ trades, lacking }: ToldRow, unit: string) {
  return trades === null || lacking === 0
    ? null
    : `${partOf(lacking, trades, `${unit}s`)} ${lacking === 1 ? 'has' : 'have'} no known profit`
}

