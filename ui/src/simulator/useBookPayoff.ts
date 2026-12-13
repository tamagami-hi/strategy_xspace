import type { BookLeg, ManualBook } from '../api/types/book'
import type { Payoff } from '../api/types/payoff'
import { usePayoff } from '../api/queries/payoff'

export function bookKey(book: ManualBook | null) {
  return (book?.legs ?? []).map((leg) => `${leg.id}:${leg.lots}:${leg.exits.length}`).join(',')
}

export function fillsOf(book: ManualBook | null) {
  return (book?.legs ?? []).reduce((sum, leg) => sum + 1 + leg.exits.length, 0)
}

export function includedMtm(legs: BookLeg[], payoff: Payoff) {
  const included = new Set(payoff.legs.map((each) => each.leg))
  return legs
    .filter((leg) => included.has(leg.id))
    .reduce<number | null>((sum, { realised_paise: realised, mtm_paise: mtm }) => (sum === null || realised === null || mtm === null ? null : sum + realised + mtm), 0)
}

export function useBookPayoff(id: string, ts: number, book: ManualBook | null, left: ReadonlySet<number>, wanted: boolean) {
  const legs = book?.legs ?? []
  const included = legs.filter((leg) => !left.has(leg.id)).map((leg) => leg.id)
  const include = included.length === legs.length ? null : included
  const read = usePayoff(id, ts, include, bookKey(book), wanted && included.length > 0)
  return { read, placed: legs.length > 0, included: included.length > 0 }
}

export type BookPayoff = ReturnType<typeof useBookPayoff>
