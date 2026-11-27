import { useState } from 'react'

export interface AskedRow<T> {
  asked: T | null
  ask: (row: T) => void
  done: () => void
}

export function useAskedRow<T extends { id: string }>(rows: readonly T[], reread?: () => unknown): AskedRow<T> {
  const [chosen, setChosen] = useState<T | null>(null)
  const asked = chosen === null ? null : (rows.find((row) => row.id === chosen.id) ?? chosen)
  return {
    asked,
    ask: (row) => {
      setChosen(row)
      void reread?.()
    },
    done: () => setChosen(null),
  }
}
