import { useCallback, useState } from 'react'
import { rootFontPixels } from '../charts/figures'

export function useIsWide(leastRem: number) {
  const [isWide, setWide] = useState(false)
  const measure = useCallback(
    (element: HTMLElement | null) => {
      if (element === null || typeof ResizeObserver !== 'function') {
        return undefined
      }
      const observer = new ResizeObserver(([{ contentRect }]) => setWide(contentRect.width >= leastRem * rootFontPixels()))
      observer.observe(element)
      return () => observer.disconnect()
    },
    [leastRem],
  )
  return { isWide, measure }
}
