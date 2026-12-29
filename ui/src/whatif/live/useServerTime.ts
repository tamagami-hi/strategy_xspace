import { useEffect, useState } from 'react'
import type { LiveStatus } from '../../api/types/live'
import { nextTurn } from './hours'

export function useServerTime(status: LiveStatus | undefined, readAt: number): number {
  const [reached, setReached] = useState(0)
  const told = status?.now_ts ?? 0
  const now = Math.max(told, reached)
  const next = status === undefined ? null : nextTurn(status, now)
  useEffect(() => {
    if (next === null) {
      return undefined
    }
    const waiting = setTimeout(() => setReached(next), Math.max(0, next - told - (Date.now() - readAt)))
    return () => clearTimeout(waiting)
  }, [next, told, readAt])
  return now
}
