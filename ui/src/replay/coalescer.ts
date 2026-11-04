export function createCoalescer<Event>(apply: (events: Event[]) => void) {
  let waiting: Event[] = []
  let frame: number | null = null
  let stopped = false
  const run = () => {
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
