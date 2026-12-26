import { useEffect } from 'react'
import { useKept } from '../pages/shell/kept'
import { pointer } from './pointer'

const GAP_MS = 334

export function usePointed(): number | null {
  const [minute, setMinute] = useKept<number | null>('whatif:pointed', null)
  useEffect(() => {
    let toldAt = Number.NEGATIVE_INFINITY
    let timer: ReturnType<typeof setTimeout> | undefined
    let newest: number | null = null
    const tell = () => {
      timer = undefined
      toldAt = Date.now()
      setMinute(newest)
    }
    const stop = pointer.watch((at) => {
      if (at === null) {
        return
      }
      newest = at
      timer ??= setTimeout(tell, Math.max(0, toldAt + GAP_MS - Date.now()))
    })
    return () => {
      stop()
      clearTimeout(timer)
    }
  }, [setMinute])
  return minute
}
