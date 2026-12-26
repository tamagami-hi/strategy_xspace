import { useCallback, useRef } from 'react'
import type { SeenHolder } from './charts/whatIfPane'

export function useSeen() {
  const held = useRef(new Map<string, SeenHolder>())
  return useCallback((chart: string): SeenHolder => {
    const holder = held.current.get(chart) ?? { current: null }
    held.current.set(chart, holder)
    return holder
  }, [])
}
