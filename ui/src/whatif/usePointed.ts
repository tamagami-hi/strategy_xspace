import { useEffect, useState } from 'react'
import { useKept } from '../pages/shell/kept'
import { type PointerListener, pointer } from './pointer'

const GAP_MS = 334

function follow(tell: PointerListener, staysWhenLeft: boolean) {
  let toldAt = Number.NEGATIVE_INFINITY
  let timer: ReturnType<typeof setTimeout> | undefined
  let newest: number | null = null
  const told = () => {
    timer = undefined
    toldAt = Date.now()
    tell(newest)
  }
  const stop = pointer.watch((at) => {
    if (at === null && staysWhenLeft) {
      return
    }
    newest = at
    timer ??= setTimeout(told, Math.max(0, toldAt + GAP_MS - Date.now()))
  })
  return () => {
    stop()
    clearTimeout(timer)
  }
}

export function usePointed(): number | null {
  const [minute, setMinute] = useKept<number | null>('whatif:pointed', null)
  useEffect(() => follow(setMinute, true), [setMinute])
  return minute
}

export function usePointing(): number | null {
  const [minute, setMinute] = useState<number | null>(null)
  useEffect(() => follow(setMinute, false), [])
  return minute
}
