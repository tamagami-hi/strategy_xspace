export function createCoalescer<Event>(apply: (events: Event[]) => void, gapMs = 0) {
  let waiting: Event[] = []
  let frame: number | null = null
  let stopped = false
  let shownAt = Number.NEGATIVE_INFINITY
  const run = (now: number) => {
    if (now - shownAt < gapMs) {
      frame = requestAnimationFrame(run)
      return
    }
    shownAt = now
    const events = waiting
    waiting = []
    frame = null
    apply(events)
  }
  return {
    push(event: Event) {
      if (stopped) {
        return
      }
      waiting = [...waiting, event]
      frame ??= requestAnimationFrame(run)
    },
    stop() {
      stopped = true
      waiting = []
      if (frame !== null) {
        cancelAnimationFrame(frame)
      }
      frame = null
    },
  }
}
