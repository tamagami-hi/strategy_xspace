import { act } from '@testing-library/react'
import { vi } from 'vitest'

type Report = (entries: { target: Element; isIntersecting: boolean }[]) => void

interface Watcher {
  report: Report
  margin: string | undefined
  root: Element | null
  watched: Set<Element>
}

interface Options {
  root?: Element | null
  rootMargin?: string
}

function smallCharts() {
  return [...document.querySelectorAll('[data-place][data-big="false"]')]
}

export function stubIntersections() {
  const watchers: Watcher[] = []
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      readonly root: Element | null
      private readonly mine: Watcher
      constructor(report: Report, { root = null, rootMargin }: Options = {}) {
        this.root = root
        this.mine = { report, margin: rootMargin, root, watched: new Set() }
        watchers.push(this.mine)
      }
      observe(target: Element) {
        this.mine.watched.add(target)
      }
      unobserve(target: Element) {
        this.mine.watched.delete(target)
      }
      disconnect() {
        this.mine.watched.clear()
      }
    },
  )
  const working = () => watchers.filter(({ watched }) => watched.size > 0)
  return {
    margins: () => [...new Set(working().map((each) => each.margin))],
    roots: () => [...new Set(working().map((each) => each.root))],
    show(isNear: (at: number) => boolean) {
      act(() => {
        for (const { watched, report } of working()) {
          report([...watched].map((target) => ({ target, isIntersecting: isNear(smallCharts().indexOf(target)) })))
        }
      })
    },
  }
}
