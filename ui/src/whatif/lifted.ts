import { useSyncExternalStore } from 'react'
import { whenForgotten } from '../pages/shell/kept'

const listeners = new Set<() => void>()
let held: number | null = null

export const lifted = {
  now: () => held,
  put(path: number | null) {
    if (path !== held) {
      held = path
      listeners.forEach((listener) => listener())
    }
  },
  watch(listener: () => void) {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  },
}

export function useLifted() {
  return useSyncExternalStore(lifted.watch, lifted.now)
}

whenForgotten(() => lifted.put(null))
