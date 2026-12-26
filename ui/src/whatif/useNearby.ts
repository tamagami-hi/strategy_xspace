import { useCallback, useRef, useState } from 'react'

const ONE_SCREEN_AROUND = '100% 0%'
const NONE: ReadonlySet<string> = new Set()

function placeOf(target: Element) {
  return target.getAttribute('data-place') ?? ''
}

function afterReport(near: ReadonlySet<string>, entries: readonly IntersectionObserverEntry[]) {
  const changed = entries.filter(({ target, isIntersecting }) => near.has(placeOf(target)) !== isIntersecting)
  if (changed.length === 0) {
    return near
  }
  const gone = new Set(changed.filter((entry) => !entry.isIntersecting).map((entry) => placeOf(entry.target)))
  const come = changed.filter((entry) => entry.isIntersecting).map((entry) => placeOf(entry.target))
  return new Set([...[...near].filter((place) => !gone.has(place)), ...come])
}

export function useNearby() {
  const [near, setNear] = useState(NONE)
  const observer = useRef<IntersectionObserver | null>(null)
  const watch = useCallback((element: HTMLElement | null) => {
    if (element === null) {
      return undefined
    }
    observer.current ??= new IntersectionObserver((entries) => setNear((held) => afterReport(held, entries)), {
      rootMargin: ONE_SCREEN_AROUND,
    })
    const watching = observer.current
    watching.observe(element)
    return () => watching.unobserve(element)
  }, [])
  return { near, watch }
}

export type Nearby = ReturnType<typeof useNearby>
