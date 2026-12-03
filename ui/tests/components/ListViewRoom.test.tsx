import { act, cleanup, render, screen } from '@testing-library/react'
import type { CSSProperties, ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ListView } from '../../src/components/ListView'
import { SETTLE_MS } from '../../src/components/useRoomBelow'
import { VirtualTable } from '../../src/components/VirtualTable'
import { WideTable } from '../../src/pages/admin/WideTable'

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
const BAR = 60
const SIDE = 240
const WIDTH = 1280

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

function box(top: number, bottom: number, left = SIDE, right = WIDTH) {
  const [shownTop, shownBottom] = [top - layout.scrolled, bottom - layout.scrolled]
  const height = shownBottom - shownTop
  const width = right - left
  return { top: shownTop, bottom: shownBottom, left, right, width, height, x: left, y: shownTop, toJSON: () => ({}) } as DOMRect
}

function placed(this: HTMLElement) {
  if (this.querySelector(':scope > table, :scope > p')) {
    return box(layout.tableTop, layout.tableTop + TABLE_HEIGHT)
  }
  const { top, bottom, left, right } = this.dataset
  return top === undefined ? box(0, 0) : box(Number(top), Number(bottom), Number(left ?? SIDE), Number(right ?? WIDTH))
}

function onAPage(content: ReactNode) {
  return (
    <>
      <aside style={{ position: 'sticky' }} data-top={0} data-bottom={layout.windowHeight} data-left={0} data-right={SIDE} />
      <header style={{ position: 'sticky' }} data-top={0} data-bottom={BAR} />
      <main style={{ paddingBottom: `${PAGE_END}px` }}>
        <section style={{ paddingBottom: `${PANEL_END}px` }}>{content}</section>
      </main>
    </>
  )
}

function aList(rows: Row[] = ROWS) {
  return onAPage(
    <ListView keep="list:room" label="Runs" rows={rows} columns={COLUMNS} rowKey={(row) => row.id} empty="No run yet" />,
  )
}

function aTable(after: ReactNode = null, holder: CSSProperties = {}, rows: Row[] = ROWS) {
  const tableEnd = layout.tableTop + TABLE_HEIGHT
  return onAPage(
    <>
      <div data-top={layout.tableTop} data-bottom={tableEnd} style={holder}>
        <VirtualTable label="Runs" rows={rows} columns={COLUMNS} rowKey={(row) => row.id} empty="No run yet" />
      </div>
      {after}
    </>,
  )
}

function rem(pixels: number) {
  return `${pixels / ROOT_FONT}rem`
}

function heldAt(element: HTMLElement) {
  return [element.style.minHeight, element.style.maxHeight]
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

describe('a wide table, which scrolls only sideways, fills the window below it', () => {
  it('stretches to its room and takes no maximum, as it never scrolls down', () => {
    render(
      onAPage(
        <WideTable label="Users">
          <tbody>
            <tr>
              <td>ann</td>
            </tr>
          </tbody>
        </WideTable>,
      ),
    )
    const wide = screen.getByRole('table', { name: 'Users' }).parentElement as HTMLElement
    expect(heldAt(wide)).toEqual([rem(1000 - 200 - PANEL_END - PAGE_END), ''])
  })
})

const BELOW = { 'data-top': 200 + TABLE_HEIGHT + GAP, 'data-bottom': 200 + TABLE_HEIGHT + GAP + 5 * CONTROL }
const FULL_ROOM = rem(1000 - 200 - PANEL_END - PAGE_END)
const MORE_ROOM = rem(1000 - 200 - GAP - CONTROL - PANEL_END - PAGE_END)

describe("a ListView's table fills the window below it", () => {
  it('takes the room from its top to the window bottom, less the padding below it, as its height, however few its rows', () => {
    render(aList())
    expect(heldAt(scroller())).toEqual([rem(1000 - 200 - PANEL_END - PAGE_END), rem(1000 - 200 - PANEL_END - PAGE_END)])
    cleanup()
    render(aList(ROWS.slice(0, 2)))
    expect(heldAt(scroller())).toEqual([rem(1000 - 200 - PANEL_END - PAGE_END), rem(1000 - 200 - PANEL_END - PAGE_END)])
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

  it('scrolls inside a window under the bar, not under the side menu stuck beside it, when its room is less than half the window, stretched to its room', () => {
    layout.windowHeight = 300
    render(aList())
    expect(heldAt(scroller())).toEqual([rem(300 - 200 - PANEL_END - PAGE_END), rem(300 - BAR - PANEL_END - PAGE_END)])
  })

  it('takes no height of its own when it starts below the first window, and scrolls inside a window under the bar', () => {
    layout.tableTop = 1200
    render(aList())
    expect(heldAt(scroller())).toEqual(['', rem(1000 - BAR - PANEL_END - PAGE_END)])
  })

  it('fills the room with an empty list too, and keeps it once its first rows arrive', () => {
    const { rerender } = render(aList([]))
    const empty = screen.getByText('No run yet').parentElement as HTMLElement
    expect(heldAt(empty)).toEqual([rem(1000 - 200 - PANEL_END - PAGE_END), rem(1000 - 200 - PANEL_END - PAGE_END)])
    rerender(aList(ROWS))
    expect(scroller()).toBe(empty)
    expect(heldAt(scroller())).toEqual([rem(1000 - 200 - PANEL_END - PAGE_END), rem(1000 - 200 - PANEL_END - PAGE_END)])
  })
})

describe('a table that fills the window leaves room for what follows it', () => {
  it('leaves room for a control below it, such as a load-more button, and the gap before it', () => {
    const below = layout.tableTop + TABLE_HEIGHT + GAP
    render(aTable(<div data-top={below} data-bottom={below + CONTROL} />))
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - GAP - CONTROL - PANEL_END - PAGE_END))
  })

  it('leaves room before the page is painted for a bar that mounts below it with its rows, such as a load-more bar', async () => {
    const frames: FrameRequestCallback[] = []
    vi.stubGlobal('requestAnimationFrame', (frame: FrameRequestCallback) => frames.push(frame))
    vi.stubGlobal('cancelAnimationFrame', () => {})
    const below = layout.tableTop + TABLE_HEIGHT + GAP
    const { rerender } = render(aTable(null, {}, []))
    expect((screen.getByText('No run yet').parentElement as HTMLElement).style.maxHeight).toBe(FULL_ROOM)
    await act(async () => {
      rerender(aTable(<div data-top={below} data-bottom={below + CONTROL} />))
    })
    expect(heldAt(scroller())).toEqual([MORE_ROOM, MORE_ROOM])
    expect(frames).toHaveLength(0)
  })

  it('takes the room again before the page is painted when its rows replace its empty text, as what holds it may change with them', async () => {
    vi.stubGlobal('requestAnimationFrame', () => 1)
    const { rerender } = render(aTable(null, { paddingBottom: `${MARGIN}px` }, []))
    await act(async () => {
      rerender(aTable(null, {}, ROWS))
    })
    expect(heldAt(scroller())).toEqual([FULL_ROOM, FULL_ROOM])
  })

  it('takes nothing beside it for something below it', () => {
    render(aTable(<div data-top={layout.tableTop} data-bottom={layout.tableTop + 2 * TABLE_HEIGHT} />))
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - PANEL_END - PAGE_END))
  })

  it('stretches to its room but leaves the shared cap of one window to hold it when what follows takes more than half the window', () => {
    const below = layout.tableTop + TABLE_HEIGHT + GAP
    render(aTable(<div data-top={below} data-bottom={below + TABLE_HEIGHT} />))
    expect(heldAt(scroller())).toEqual([rem(1000 - 200 - GAP - TABLE_HEIGHT - PANEL_END - PAGE_END), ''])
    expect(watchingThePage().length).toBeGreaterThan(0)
  })

  it('fills the window as a short table on any page, its blank inside its panel', () => {
    render(aTable(null, {}, ROWS.slice(0, 1)))
    expect(heldAt(scroller())).toEqual([FULL_ROOM, FULL_ROOM])
  })
})

describe('what floats over the page, or is hidden, is not below the table', () => {
  it('takes no room for an open menu laid over the page from outside it', () => {
    render(aTable(createPortal(<div role="menu" style={{ position: 'fixed' }} {...BELOW} />, document.body)))
    expect(scroller().style.maxHeight).toBe(FULL_ROOM)
  })

  it.each([
    ['placed absolutely', <div key="placed" style={{ position: 'absolute' }} {...BELOW} />],
    ['hidden', <div key="hidden" hidden {...BELOW} />],
    ['hidden from the reader', <div key="unread" aria-hidden="true" {...BELOW} />],
  ])('takes no room for something %s after it', (_, after) => {
    render(aTable(after))
    expect(scroller().style.maxHeight).toBe(FULL_ROOM)
  })

  it('leaves room for the bottom margin of what holds it', () => {
    render(aTable(null, { marginBottom: `${MARGIN}px` }))
    expect(scroller().style.maxHeight).toBe(rem(1000 - 200 - MARGIN - PANEL_END - PAGE_END))
  })
})

describe('the room is measured sparingly', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it('measures at most twice while its holders resize every frame, as the side menu folds', () => {
    vi.useFakeTimers()
    render(aTable())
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
    render(aTable())
    document.documentElement.style.fontSize = '20px'
    sizesChanged(document.documentElement)
    expect(scroller().style.maxHeight).toBe(`${(1000 - 200 - PANEL_END - PAGE_END) / 20}rem`)
  })

  it('fits a resized window in the next frame', () => {
    const frames: FrameRequestCallback[] = []
    vi.stubGlobal('requestAnimationFrame', (frame: FrameRequestCallback) => frames.push(frame))
    vi.stubGlobal('cancelAnimationFrame', () => {})
    render(aTable())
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
