import type { EventKind } from '../../api/types/whatifEvents'
import { whenForgotten } from '../../pages/shell/kept'

const listeners = new Set<() => void>()
let held: EventKind | null = null

export const blockGoal = {
  ask(kind: EventKind | null) {
    held = kind
    listeners.forEach((listener) => listener())
  },
  take(kind: EventKind) {
    const isAsked = held === kind
    if (isAsked) {
      held = null
    }
    return isAsked
  },
  watch(listener: () => void) {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  },
}

whenForgotten(() => blockGoal.ask(null))
