import type { Range } from '../../api/queries/strategies'
import type { LockedHoldout } from '../../api/types'
import { rangeProblem } from './setup'

function lockNote({ strategy_id: holder, strategy_name: name, from_date: from, to_date: to }: LockedHoldout, strategy: string) {
  const whose =
    holder === strategy
      ? `this strategy's locked hold-out, ${from} to ${to}.`
      : `the locked hold-out of your strategy “${name}”, ${from} to ${to}, in the same family of copies.`
  return `These dates touch ${whose} Choose dates clear of it, or spend it first.`
}

export function lockNotes(locks: readonly LockedHoldout[] | null | undefined, strategy: string, range: Range | null): string[] {
  if (range === null || rangeProblem(range) !== null) {
    return []
  }
  const touched = (locks ?? []).filter((lock) => lock.from_date <= range.to && lock.to_date >= range.from)
  return touched.map((lock) => lockNote(lock, strategy))
}
