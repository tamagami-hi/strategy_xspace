import type { DayRow } from '../../api/types'
import { isGap } from '../../format/dayStatus'

export interface Span {
  from: string
  to: string
}

export function spanRun(days: DayRow[] | undefined): Span | null {
  const run = (days ?? []).filter((day) => !isGap(day))
  const [first, last] = [run.at(0), run.at(-1)]
  return first && last ? { from: first.date, to: last.date } : null
}

export function ofManyYears({ from, to }: Span) {
  return from.slice(0, 4) !== to.slice(0, 4)
}
