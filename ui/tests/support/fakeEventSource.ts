type Listener = (event: { data: string }) => void

export class FakeEventSource {
  static opened: FakeEventSource[] = []
  readonly url: string
  closed = false
  onerror: (() => void) | null = null
  private readonly listeners = new Map<string, Listener[]>()

  constructor(url: string) {
    this.url = url
    FakeEventSource.opened.push(this)
  }

  addEventListener(kind: string, listener: Listener) {
    this.listeners.set(kind, [...(this.listeners.get(kind) ?? []), listener])
  }

  close() {
    this.closed = true
  }

  send(kind: string, data: unknown) {
    for (const listener of this.listeners.get(kind) ?? []) {
      listener({ data: JSON.stringify(data) })
    }
  }

  fail() {
    this.onerror?.()
  }
}
