import { weeklyStartOf } from './weeklyStarts'

export interface RangeStart {
  date: string
  why: 'weekly' | 'chain' | 'rows'
}

export interface ChainDates {
  held: readonly string[]
  runnable: readonly string[]
}

export function firstOf(dates: readonly string[]): string | null {
  return dates.toSorted().at(0) ?? null
}

export function rangeStartOf(named: { kind: 'index' | 'stock'; name: string }, { held, runnable }: ChainDates): RangeStart | null {
  const weekly = weeklyStartOf(named)
  if (weekly !== null) {
    return { date: weekly, why: 'weekly' }
  }
  const first = firstOf(runnable)
  return first === null ? null : { date: first, why: first === firstOf(held) ? 'chain' : 'rows' }
}
