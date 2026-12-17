import { useRef, useState } from 'react'
import { usePlaceOrder, useUndoLeg } from '../api/queries/book'
import type { ManualBook, OrderAsked, OrderFilled } from '../api/types/book'
import { replayStore } from '../replay/replayStore'

export function useBookOrders(id: string) {
  const placing = usePlaceOrder()
  const undoing = useUndoLeg()
  const [refused, setRefused] = useState<Error | null>(null)
  const [last, setLast] = useState<OrderFilled | null>(null)
  const flying = useRef(new Map<string, string>())
  const leaving = useRef(new Set<number>())
  const booked = (filled: OrderFilled) => {
    setLast(filled)
    replayStore.booked(id, filled.book)
  }
  const order = (asked: OrderAsked) => {
    setRefused(null)
    setLast(null)
    const same = JSON.stringify(asked)
    const key = flying.current.get(same) ?? crypto.randomUUID()
    flying.current.set(same, key)
    placing
      .mutateAsync({ id, order: { ...asked, key } })
      .then(booked, setRefused)
      .finally(() => flying.current.delete(same))
  }
  const undo = (legs: readonly number[], then?: OrderAsked) => {
    const fresh = legs.filter((leg) => !leaving.current.has(leg))
    if (fresh.length === 0) {
      return
    }
    setRefused(null)
    setLast(null)
    fresh.forEach((leg) => leaving.current.add(leg))
    const each = fresh.reduce<Promise<ManualBook | null>>((before, leg) => before.then(() => undoing.mutateAsync({ id, leg })), Promise.resolve(null))
    each
      .then((book) => {
        if (book !== null) {
          replayStore.booked(id, book)
        }
        if (then !== undefined) {
          order(then)
        }
      }, setRefused)
      .finally(() => fresh.forEach((leg) => leaving.current.delete(leg)))
  }
  return { order, undo, refused, last }
}
