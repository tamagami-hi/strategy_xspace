import { type RefObject, useLayoutEffect } from 'react'
import { rootFontPixels } from '../charts/figures'

function topOf(area: HTMLElement) {
  const full = document.fullscreenElement
  const above = full?.contains(area) ? full.scrollTop - full.getBoundingClientRect().top : window.scrollY
  return area.getBoundingClientRect().top + above
}

export function useWorkTop(viewer: RefObject<HTMLElement | null>, work: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const root = viewer.current
    const area = work.current
    if (!root || !area) {
      return undefined
    }
    const place = () => {
      const top = topOf(area)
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
    document.addEventListener('fullscreenchange', place)
    return () => {
      watching?.disconnect()
      window.removeEventListener('resize', place)
      document.removeEventListener('fullscreenchange', place)
    }
  }, [viewer, work])
}
