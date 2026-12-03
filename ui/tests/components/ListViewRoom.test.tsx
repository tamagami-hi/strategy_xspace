import { act, render, screen } from '@testing-library/react'
import type { CSSProperties, ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ListView } from '../../src/components/ListView'
import { SETTLE_MS } from '../../src/components/useRoomBelow'
import { VirtualTable } from '../../src/components/VirtualTable'

interface Row {
  id: number
  name: string
}

const ROWS: Row[] = Array.from({ length: 200 }, (_, id) => ({ id, name: `run ${id}` }))
const COLUMNS = [{ key: 'name', header: 'Run', rem: 6, cell: (row: Row) => row.name }]
const ROOT_FONT = 16
const PAGE_END = 40
const PANEL_END = 8
const TABLE_HEIGHT = 600
const GAP = 12
const CONTROL = 40
const MARGIN = 10
const FRAME_MS = 16
const FRAMES = 20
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

function watching(target: Element) {
  return watchers.filter((watcher) => watcher.watched.has(target))
}

function watchingThePage() {
  return watching(document.querySelector('main') as Element)
}

function sizesChanged(target: Element = document.querySelector('main') as Element) {
  const found = watching(target)
  expect(found.length).toBeGreaterThan(0)
  act(() => {
    for (const watcher of found) {
      watcher.callback([], watcher as unknown as ResizeObserver)
    }
  })
}

function scroller() {
  return screen.getByRole('table', { name: 'Runs' }).parentElement as HTMLElement
}

function box(top: number, bottom: number) {
  const [shownTop, shownBottom] = [top - layout.scrolled, bottom - layout.scrolled]
  const height = shownBottom - shownTop
  return { top: shownTop, bottom: shownBottom, left: 0, right: 0, width: 0, height, x: 0, y: shownTop, toJSON: () => ({}) } as DOMRect
}

function placed(this: HTMLElement) {
  if (this.querySelector(':scope > table')) {
    return box(layout.tableTop, layout.tableTop + TABLE_HEIGHT)
  }
  const { top, bottom } = this.dataset
  return top === undefined ? box(0, 0) : box(Number(top), Number(bottom))
}

function onAPage(content: ReactNode) {
  return (
    <main style={{ paddingBottom: `${PAGE_END}px` }}>
      <section style={{ paddingBottom: `${PANEL_END}px` }}>{content}</section>
    </main>
  )
}

function aList(rows: Row[] = ROWS) {
  return onAPage(
    <ListView keep="list:room" label="Runs" rows={rows} columns={COLUMNS} rowKey={(row) => row.id} empty="No run yet" />,
  )
}

function aTable(fills: boolean, after: ReactNode = null, holder: CSSProperties = {}) {
  const tableEnd = layout.tableTop + TABLE_HEIGHT
  return onAPage(
    <>
      <div data-top={layout.tableTop} data-bottom={tableEnd} style={holder}>
        <VirtualTable label="Runs" rows={ROWS} columns={COLUMNS} rowKey={(row) => row.id} fills={fills} />
      </div>
      {after}
    </>,
  )
}

function rem(pixels: number) {
  return `${pixels / ROOT_FONT}rem`
}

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

describe("a ListView's table fills the window below it", () => {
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
    const { rerender } = render(aList([]))
    expect(screen.getByText('No run yet')).toBeInTheDocument()
    rerender(aList(ROWS))
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - PANEL_END - PAGE_END))
  })
})

describe('a table that fills the window leaves room for what follows it', () => {
  it('leaves room for a control below it, such as a load-more button, and the gap before it', () => {
    const below = layout.tableTop + TABLE_HEIGHT + GAP
    render(aTable(true, <div data-top={below} data-bottom={below + CONTROL} />))
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - GAP - CONTROL - PANEL_END - PAGE_END))
  })

  it('takes nothing beside it for something below it', () => {
    render(aTable(true, <div data-top={layout.tableTop} data-bottom={layout.tableTop + 2 * TABLE_HEIGHT} />))
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - PANEL_END - PAGE_END))
  })

  it('keeps the shared cap of every other table, which is not to fill the window', () => {
    render(aTable(false))
    expect(scroller().style.maxHeight).toBe('')
    expect(watchingThePage()).toHaveLength(0)
  })
})

const BELOW = { 'data-top': 200 + TABLE_HEIGHT + GAP, 'data-bottom': 200 + TABLE_HEIGHT + GAP + 5 * CONTROL }
const FULL_ROOM = rem(1000 - 200 - PANEL_END - PAGE_END)

describe('what floats over the page, or is hidden, is not below the table', () => {
  it('takes no room for an open menu laid over the page from outside it', () => {
    render(aTable(true, createPortal(<div role="menu" style={{ position: 'fixed' }} {...BELOW} />, document.body)))
    expect(scroller().style.maxHeight).toBe(FULL_ROOM)
  })

  it.each([
    ['placed absolutely', <div key="placed" style={{ position: 'absolute' }} {...BELOW} />],
    ['hidden', <div key="hidden" hidden {...BELOW} />],
    ['hidden from the reader', <div key="unread" aria-hidden="true" {...BELOW} />],
  ])('takes no room for something %s after it', (_, after) => {
    render(aTable(true, after))
    expect(scroller().style.maxHeight).toBe(FULL_ROOM)
  })

  it('leaves room for the bottom margin of what holds it', () => {
    render(aTable(true, null, { marginBottom: `${MARGIN}px` }))
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - MARGIN - PANEL_END - PAGE_END))
  })
})

describe('the room is measured sparingly', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it('measures at most twice while its holders resize every frame, as the side menu folds', () => {
    vi.useFakeTimers()
    render(aTable(true))
    const read = vi.spyOn(window, 'innerHeight', 'get')
    read.mockClear()
    for (let frame = 0; frame < FRAMES; frame += 1) {
      sizesChanged()
      act(() => {
        vi.advanceTimersByTime(FRAME_MS)
      })
    }
    act(() => {
      vi.advanceTimersByTime(SETTLE_MS)
    })
    expect(read.mock.calls.length).toBeLessThanOrEqual(2)
    expect(scroller().style.maxHeight).toBe(FULL_ROOM)
  })

  it('takes the room again in rem when the root font size changes', () => {
    render(aTable(true))
    document.documentElement.style.fontSize = '20px'
    sizesChanged(document.documentElement)
    expect(scroller().style.maxHeight).toBe(`${(1000 - 200 - PANEL_END - PAGE_END) / 20}rem`)
  })

  it('fits a resized window in the next frame', () => {
    const frames: FrameRequestCallback[] = []
    vi.stubGlobal('requestAnimationFrame', (frame: FrameRequestCallback) => frames.push(frame))
    vi.stubGlobal('cancelAnimationFrame', () => {})
    render(aTable(true))
    layout.windowHeight = 800
    act(() => {
      window.dispatchEvent(new Event('resize'))
    })
    expect(scroller().style.maxHeight).toBe(FULL_ROOM)
    act(() => {
      for (const frame of frames.splice(0)) {
        frame(0)
      }
    })
    expect(scroller().style.maxHeight).toBe(rem(800 - 200 - PANEL_END - PAGE_END))
  })
})
