export type StreamHandlers = Record<string, (data: unknown) => void>

function parsed(data: string) {
  try {
    return { value: JSON.parse(data) as unknown }
  } catch {
    return null
  }
}

export function openStream(path: string, handlers: StreamHandlers, onFailure?: () => void) {
  const source = new EventSource(path)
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
  source.onerror = (event) => {
    if (!('data' in event)) {
      onFailure?.()
    }
  }
  return () => source.close()
}
