import { type RefObject, useEffect, useRef } from 'react'
import { rootFontPixels } from '../../charts/figures'

const DRAG_REM = 0.25
const MAIN_BUTTON = 1

interface Held {
  watching: boolean
  measuring: boolean
  onMoved: () => void
}

export function useHandMoves(frame: RefObject<HTMLDivElement | null>, watching: boolean, measuring: boolean, onMoved: () => void) {
  const held = useRef<Held>({ watching, measuring, onMoved })
  held.current = { watching, measuring, onMoved }

  useEffect(() => {
    const area = frame.current
    if (!area) {
      return undefined
    }
    let start: { x: number; y: number } | null = null
    const moved = () => {
      start = null
      if (held.current.watching) {
        held.current.onMoved()
      }
    }
    const down = (event: PointerEvent) => {
      start = event.shiftKey || held.current.measuring ? null : { x: event.clientX, y: event.clientY }
    }
    const move = (event: PointerEvent) => {
      if (start === null || (event.buttons & MAIN_BUTTON) === 0) {
        return
      }
      const reach = DRAG_REM * rootFontPixels()
      if (Math.abs(event.clientX - start.x) > reach || Math.abs(event.clientY - start.y) > reach) {
        moved()
      }
    }
    const up = () => {
      start = null
    }
    area.addEventListener('wheel', moved, { passive: true })
    area.addEventListener('pointerdown', down)
    area.addEventListener('pointermove', move)
    area.addEventListener('pointerup', up)
    area.addEventListener('pointercancel', up)
    return () => {
      area.removeEventListener('wheel', moved)
      area.removeEventListener('pointerdown', down)
      area.removeEventListener('pointermove', move)
      area.removeEventListener('pointerup', up)
      area.removeEventListener('pointercancel', up)
    }
  }, [frame])
}
