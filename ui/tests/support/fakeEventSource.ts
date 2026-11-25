type Listener = (event: { data?: string }) => void

export class FakeEventSource {
  static readonly CLOSED = 2
  static opened: FakeEventSource[] = []
  readonly url: string
  closed = false
  readyState = 1
  onopen: (() => void) | null = null
  onerror: ((event: { data?: string }) => void) | null = null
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
    this.dispatch(kind, { data: JSON.stringify(data) })
  }

  sendText(kind: string, data: string) {
    this.dispatch(kind, { data })
  }

  fail() {
    this.dispatch('error', {})
  }

  refuse() {
    this.readyState = FakeEventSource.CLOSED
    this.dispatch('error', {})
  }

  private dispatch(kind: string, event: { data?: string }) {
    for (const listener of this.listeners.get(kind) ?? []) {
      listener(event)
    }
    if (kind === 'error') {
      this.onerror?.(event)
    }
  }
}
