import { weeklyStartOf } from './weeklyStarts'

export interface RangeStart {
  date: string
  why: 'weekly' | 'chain'
}

export function rangeStartOf(named: { kind: 'index' | 'stock'; name: string }, chainDates: readonly string[]): RangeStart | null {
  const weekly = weeklyStartOf(named)
  if (weekly !== null) {
    return { date: weekly, why: 'weekly' }
  }
  const first = chainDates.toSorted().at(0)
  return first === undefined ? null : { date: first, why: 'chain' }
}
