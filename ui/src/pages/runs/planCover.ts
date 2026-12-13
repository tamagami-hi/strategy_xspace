import type { Range } from '../../api/queries/strategies'
import type { PlanRow } from '../../api/types'
import type { SetupSpec } from '../../api/types/runs'
import { kindName } from '../../format/causes'
import { formatRupees } from '../../format/rupees'

const DAY_MS = 86_400_000
const NO_PLAN = 'none (excl. brokerage)'

export interface Uncovered {
  kind: string
  from: string | null
}

export function kindsTraded(spec: SetupSpec): string[] {
  const stock = spec.underlying.type === 'stock'
  const intraday = spec.strategy_type.type === 'intraday'
  const kinds = spec.legs.flatMap(({ instrument }) => {
    if (instrument.type === 'option') {
      return [stock ? 'stock_option' : 'index_option']
    }
    if (instrument.type === 'future') {
      return [stock ? 'stock_future' : 'index_future']
    }
    return intraday ? ['equity_intraday'] : ['equity_delivery', 'equity_intraday']
  })
  return [...new Set(kinds)]
}

export function planChoices(plans: PlanRow[]): (readonly [string, string])[] {
  const rows = plans.map((row) => [String(row.id), `${row.name}, ${row.instrument_kind}, from ${row.effective_from}`] as const)
  return [['', NO_PLAN], ...rows]
}

export function uncovered(plans: PlanRow[], chosen: string, kinds: string[], range: Range | null): Uncovered[] {
  const named = plans.find((row) => String(row.id) === chosen)?.name
  if (named === undefined || range === null) {
    return []
  }
  const rows = plans.filter((row) => row.name === named)
  return kinds.flatMap((kind): Uncovered[] => {
    const first = rows
      .filter((row) => row.instrument_kind === kind)
      .map((row) => row.effective_from)
      .sort()
      .at(0)
    if (first === undefined) {
      return [{ kind, from: null }]
    }
    return first > range.from ? [{ kind, from: first }] : []
  })
}

export interface Nothing {
  kind: string
  why: 'percentage' | 'cap'
}

function inForce(rows: PlanRow[], range: Range): PlanRow[] {
  const dated = rows.toSorted((left, right) => left.effective_from.localeCompare(right.effective_from))
  const first = dated.findLastIndex((row) => row.effective_from <= range.from)
  return dated.slice(Math.max(first, 0)).filter((row) => row.effective_from <= range.to)
}

function whyNothing(row: PlanRow): Nothing['why'] | null {
  if (row.pct_ppb === null) {
    return null
  }
  if (row.pct_ppb === 0) {
    return 'percentage'
  }
  return row.cap_paise === 0 ? 'cap' : null
}

export function chargesNothing(plans: PlanRow[], chosen: string, kinds: string[], range: Range | null): Nothing[] {
  const named = plans.find((row) => String(row.id) === chosen)?.name
  if (named === undefined || range === null) {
    return []
  }
  return kinds.flatMap((kind): Nothing[] => {
    const rows = plans.filter((row) => row.name === named && row.instrument_kind === kind)
    const why = inForce(rows, range).map(whyNothing).find((each) => each !== null)
    return why === undefined || why === null ? [] : [{ kind, why }]
  })
}

export function nothingText(plan: string, { kind, why }: Nothing) {
  return `${plan} charges ${formatRupees(0)} an order on ${kindName(kind)}: its ${why} is 0`
}

function dayBefore(date: string) {
  return new Date(Date.parse(`${date}T00:00:00Z`) - DAY_MS).toISOString().slice(0, 10)
}

function gapText({ kind, from }: Uncovered, range: Range) {
  if (from === null) {
    return `no row for ${kindName(kind)}`
  }
  const when = from > range.to ? 'in the range' : `before ${from}`
  return `no row in force for ${kindName(kind)} ${when}`
}

export function coverText(plan: string, gaps: Uncovered[], range: Range) {
  const [only] = gaps
  const dated = gaps.length === 1 && only.from !== null && only.from <= range.to
  const where = dated && only.from !== null ? `from ${range.from} to ${dayBefore(only.from)}` : 'on their fills'
  const missing = gaps.map((gap) => gapText(gap, range)).join(' and ')
  return `${plan} has ${missing}, so brokerage, GST and every net figure read unknown ${where}. Choose a plan in force from ${range.from}, or none (excl. brokerage).`
}
