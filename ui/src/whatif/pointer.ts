import { whenForgotten } from '../pages/shell/kept'

export type PointerListener = (minute: number | null) => void

const MINUTE_MS = 60_000

const listeners = new Set<PointerListener>()
let held: number | null = null

function endOfMinute(ts: number) {
  return Math.ceil(ts / MINUTE_MS) * MINUTE_MS
}

export const pointer = {
  put(ts: number | null) {
    const minute = ts === null ? null : endOfMinute(ts)
    if (minute === held) {
      return
    }
    held = minute
    for (const listener of [...listeners]) {
      listener(minute)
    }
  },
  watch(listener: PointerListener) {
    listeners.add(listener)
    if (held !== null) {
      listener(held)
    }
    return () => {
      listeners.delete(listener)
    }
  },
}

whenForgotten(() => pointer.put(null))
