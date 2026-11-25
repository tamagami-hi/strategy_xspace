export type StreamHandlers = Record<string, (data: unknown) => void>

export interface StreamOptions {
  onFailure?: () => void
  again?: boolean
}

const FIRST_WAIT_MS = 5_000
const LONGEST_WAIT_MS = 60_000

function parsed(data: string) {
  try {
    return { value: JSON.parse(data) as unknown }
  } catch {
    return null
  }
}

function listen(source: EventSource, handlers: StreamHandlers, onFailure?: () => void) {
  for (const [kind, handle] of Object.entries(handlers)) {
    source.addEventListener(kind, (event) => {
      const { data } = event as MessageEvent<string | undefined>
      if (data === undefined) {
        return
      }
      const read = parsed(data)
      if (read) {
        handle(read.value)
      } else {
        onFailure?.()
      }
    })
  }
}

export function openStream(path: string, handlers: StreamHandlers, { onFailure, again = false }: StreamOptions = {}) {
  let source: EventSource
  let waiting: ReturnType<typeof setTimeout> | undefined
  let wait = FIRST_WAIT_MS
  const open = () => {
    source = new EventSource(path)
    listen(source, handlers, onFailure)
    source.onopen = () => {
      wait = FIRST_WAIT_MS
    }
    source.onerror = (event) => {
      if ('data' in event) {
        return
      }
      onFailure?.()
      if (again && source.readyState === EventSource.CLOSED) {
        waiting = setTimeout(open, wait)
        wait = Math.min(wait * 2, LONGEST_WAIT_MS)
      }
    }
  }
  open()
  return () => {
    clearTimeout(waiting)
    source.close()
  }
}
