import { useCallback, useState } from 'react'

export function useInView() {
  const [isInView, setInView] = useState(false)
  const watch = useCallback((element: HTMLElement | null) => {
    if (element === null) {
      return undefined
    }
    const observer = new IntersectionObserver((entries) => setInView(entries.at(-1)?.isIntersecting === true))
    observer.observe(element)
    return () => observer.disconnect()
  }, [])
  return { isInView, watch }
}
