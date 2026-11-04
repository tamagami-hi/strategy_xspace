export type StreamHandlers = Record<string, (data: unknown) => void>

export function openStream(path: string, handlers: StreamHandlers, onFailure?: () => void) {
  const source = new EventSource(path)
  for (const [kind, handle] of Object.entries(handlers)) {
    source.addEventListener(kind, (event) => {
      const { data } = event as MessageEvent<string | undefined>
      if (data !== undefined) {
        handle(JSON.parse(data))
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
