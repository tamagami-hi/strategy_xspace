import { type RefObject, useLayoutEffect } from 'react'
import { rootFontPixels } from '../charts/figures'

export function useWorkTop(viewer: RefObject<HTMLElement | null>, work: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const root = viewer.current
    const area = work.current
    if (!root || !area) {
      return undefined
    }
    const place = () => {
      const top = area.getBoundingClientRect().top + window.scrollY
      root.style.setProperty('--work-top', `${top / rootFontPixels()}rem`)
    }
    place()
    const watching = typeof ResizeObserver === 'function' ? new ResizeObserver(place) : null
    for (const each of [root, root.parentElement]) {
      if (each) {
        watching?.observe(each)
      }
    }
    window.addEventListener('resize', place)
    return () => {
      watching?.disconnect()
      window.removeEventListener('resize', place)
    }
  }, [viewer, work])
}
