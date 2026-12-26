import { act } from '@testing-library/react'
import { vi } from 'vitest'

type Report = (entries: { target: Element; isIntersecting: boolean }[]) => void

interface Watcher {
  report: Report
  margin: string | undefined
  watched: Set<Element>
}

function placeOf(target: Element) {
  return [...document.querySelectorAll('[data-place]')].indexOf(target)
}

export function stubIntersections() {
  const watchers: Watcher[] = []
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      private readonly mine: Watcher
      constructor(report: Report, options?: { rootMargin?: string }) {
        this.mine = { report, margin: options?.rootMargin, watched: new Set() }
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
  return {
    margins: () => [...new Set(watchers.map((each) => each.margin))],
    places: () => watchers.flatMap((each) => [...each.watched]),
    show(isNear: (at: number) => boolean) {
      act(() => {
        for (const { watched, report } of watchers) {
          if (watched.size > 0) {
            report([...watched].map((target) => ({ target, isIntersecting: isNear(placeOf(target)) })))
          }
        }
      })
    },
  }
}
