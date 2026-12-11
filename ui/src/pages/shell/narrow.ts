import { useSyncExternalStore } from 'react'

export const NARROW_SCREEN = '(max-width: 48rem)'

function query(): MediaQueryList | null {
  return typeof window.matchMedia === 'function' ? window.matchMedia(NARROW_SCREEN) : null
}

function subscribe(onChange: () => void): () => void {
  const list = query()
  list?.addEventListener?.('change', onChange)
  return () => list?.removeEventListener?.('change', onChange)
}

function narrowNow(): boolean {
  return query()?.matches ?? false
}

export function useNarrow(): boolean {
  return useSyncExternalStore(subscribe, narrowNow, () => false)
}
