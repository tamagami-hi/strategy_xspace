import { act, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ListView } from '../../src/components/ListView'

interface Row {
  id: number
  name: string
}

const ROWS: Row[] = Array.from({ length: 200 }, (_, id) => ({ id, name: `run ${id}` }))
const ROOT_FONT = 16
const PAGE_END = 40
const PANEL_END = 8
const LEAST_ROOM_REM = 15

const layout = { windowHeight: 1000, tableTop: 200, scrolled: 0 }
const watchers: WatchedSizes[] = []

class WatchedSizes {
  readonly watched = new Set<Element>()
  readonly callback: ResizeObserverCallback
  constructor(callback: ResizeObserverCallback) {
    this.callback = callback
    watchers.push(this)
  }
  observe(target: Element) {
    this.watched.add(target)
  }
  unobserve(target: Element) {
    this.watched.delete(target)
  }
  disconnect() {
    this.watched.clear()
  }
}

function watchingThePage() {
  const page = document.querySelector('main') as Element
  return watchers.filter((watcher) => watcher.watched.has(page))
}

function sizesChanged() {
  const page = watchingThePage()
  expect(page.length).toBeGreaterThan(0)
  act(() => {
    for (const watcher of page) {
      watcher.callback([], watcher as unknown as ResizeObserver)
    }
  })
}

function scroller() {
  return screen.getByRole('table', { name: 'Runs' }).parentElement as HTMLElement
}

function placed(this: HTMLElement) {
  const top = this.querySelector(':scope > table') ? layout.tableTop - layout.scrolled : 0
  return { top, bottom: top, left: 0, right: 0, width: 0, height: 0, x: 0, y: top, toJSON: () => ({}) } as DOMRect
}

function aList(fills?: boolean, rows: Row[] = ROWS) {
  return (
    <main style={{ paddingBottom: `${PAGE_END}px` }}>
      <section style={{ paddingBottom: `${PANEL_END}px` }}>
        <ListView
          keep="list:room"
          label="Runs"
          rows={rows}
          columns={[{ key: 'name', header: 'Run', cell: (row) => row.name }]}
          rowKey={(row) => row.id}
          empty="No run yet"
          fills={fills}
        />
      </section>
    </main>
  )
}

function rem(pixels: number) {
  return `${pixels / ROOT_FONT}rem`
}

describe("a ListView's table fills the window below it", () => {
  beforeEach(() => {
    Object.assign(layout, { windowHeight: 1000, tableTop: 200, scrolled: 0 })
    watchers.length = 0
    document.documentElement.style.fontSize = `${ROOT_FONT}px`
    vi.stubGlobal('ResizeObserver', WatchedSizes)
    vi.stubGlobal('requestAnimationFrame', (frame: FrameRequestCallback) => {
      frame(0)
      return 1
    })
    vi.spyOn(window, 'innerHeight', 'get').mockImplementation(() => layout.windowHeight)
    vi.spyOn(window, 'scrollY', 'get').mockImplementation(() => layout.scrolled)
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(placed)
  })

  afterEach(() => {
    vi.restoreAllMocks()
    document.documentElement.style.fontSize = ''
  })

  it('takes the room from its top to the window bottom, less the padding below it, as its maximum height', () => {
    render(aList())
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - PANEL_END - PAGE_END))
  })

  it('measures its top on the page, wherever the page is scrolled to', () => {
    layout.scrolled = 120
    render(aList())
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - PANEL_END - PAGE_END))
  })

  it('takes the room again when the window is resized', () => {
    render(aList())
    layout.windowHeight = 800
    act(() => {
      window.dispatchEvent(new Event('resize'))
    })
    expect(scroller().style.maxHeight).toBe(rem(800 - 200 - PANEL_END - PAGE_END))
  })

  it('takes the room again when what is above it changes height', () => {
    render(aList())
    layout.tableTop = 264
    sizesChanged()
    expect(scroller().style.maxHeight).toBe(rem(1000 - 264 - PANEL_END - PAGE_END))
  })

  it('keeps room for a few rows when the window leaves it less', () => {
    layout.windowHeight = 300
    render(aList())
    expect(scroller().style.maxHeight).toBe(`${LEAST_ROOM_REM}rem`)
  })

  it('takes the room once its first rows arrive', () => {
    const { rerender } = render(aList(undefined, []))
    expect(screen.getByText('No run yet')).toBeInTheDocument()
    rerender(aList(undefined, ROWS))
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - PANEL_END - PAGE_END))
  })

  it('keeps the shared cap of every other table when it is not to fill the window', () => {
    render(aList(false))
    expect(scroller().style.maxHeight).toBe('')
    expect(watchingThePage()).toHaveLength(0)
  })
})
