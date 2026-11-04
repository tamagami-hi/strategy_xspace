export type StreamHandlers = Record<string, (data: unknown) => void>

export function openStream(path: string, handlers: StreamHandlers, onFailure?: () => void) {
  const source = new EventSource(path)
  for (const [kind, handle] of Object.entries(handlers)) {
    source.addEventListener(kind, (event) => handle(JSON.parse((event as MessageEvent<string>).data)))
  }
  source.onerror = () => onFailure?.()
  return () => source.close()
}
