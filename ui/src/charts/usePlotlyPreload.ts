import { useEffect } from 'react'
import { preloadPlotly } from './plotlyBundles'

const PRELOAD_AFTER_MS = 3_000

export function usePlotlyPreload(signedIn: boolean) {
  useEffect(() => {
    if (!signedIn) {
      return
    }
    const waiting = setTimeout(() => void preloadPlotly(), PRELOAD_AFTER_MS)
    return () => clearTimeout(waiting)
  }, [signedIn])
}
