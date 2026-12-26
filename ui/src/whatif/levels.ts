import { useSyncExternalStore } from 'react'
import { whenForgotten } from '../pages/shell/kept'
import type { NamedLevel } from './charts/levels'

export type LevelsByChart = Readonly<Record<string, readonly NamedLevel[]>>

const NONE: readonly NamedLevel[] = []
const owners = new Map<string, LevelsByChart>()
const listeners = new Set<() => void>()
let joined: ReadonlyMap<string, readonly NamedLevel[]> = new Map()

function join() {
  const charts = new Set([...owners.values()].flatMap(Object.keys))
  joined = new Map(
    [...charts].map((of) => {
      const lists = [...owners.values()].flatMap((byChart) => (byChart[of] ? [byChart[of]] : []))
      return [of, lists.length === 1 ? lists[0] : lists.flat()]
    }),
  )
  for (const listener of listeners) {
    listener()
  }
}

export const chartLevels = {
  put(owner: string, byChart: LevelsByChart) {
    owners.set(owner, byChart)
    join()
  },
  drop(owner: string) {
    if (owners.delete(owner)) {
      join()
    }
  },
}

function heard(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function useChartLevels(of: string | null): readonly NamedLevel[] {
  return useSyncExternalStore(heard, () => (of === null ? NONE : (joined.get(of) ?? NONE)))
}

whenForgotten(() => {
  owners.clear()
  join()
})
