import { type PointerEvent, useRef } from 'react'
import { rootFontPixels } from '../../charts/figures'

const DRAG_REM = 0.25
const MAIN_BUTTON = 1

export function useDragged(watching: boolean, onDragged: () => void) {
  const start = useRef<{ x: number; y: number } | null>(null)
  return {
    onPointerDown: ({ clientX, clientY }: PointerEvent) => {
      start.current = { x: clientX, y: clientY }
    },
    onPointerMove: ({ buttons, clientX, clientY }: PointerEvent) => {
      if (!watching || start.current === null || (buttons & MAIN_BUTTON) === 0) {
        return
      }
      if (Math.hypot(clientX - start.current.x, clientY - start.current.y) > DRAG_REM * rootFontPixels()) {
        onDragged()
      }
    },
  }
}
