import { useEffect, useRef } from 'react'
import type { ReplayMoves } from './useReplayMoves'

const SECOND = 1
const MINUTE = 60
const TYPED_IN =
  'input, select, textarea, [contenteditable="true"], [role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"], [role="tablist"]'
const PRESSED = 'button, a'
const SLID = 'input[type="range"]'

function isIn(target: EventTarget | null, what: string) {
  return target instanceof Element && target.closest(what) !== null
}

export function useKeys(moves: Pick<ReplayMoves, 'toggle' | 'by'>) {
  const latest = useRef(moves)
  useEffect(() => {
    latest.current = moves
  })
  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) {
        return
      }
      const slides = isIn(event.target, SLID)
      if (isIn(event.target, TYPED_IN) && !(slides && event.key === ' ')) {
        return
      }
      const span = event.shiftKey ? MINUTE : SECOND
      if (event.key === ' ' && !isIn(event.target, PRESSED)) {
        event.preventDefault()
        if (!event.repeat) {
          latest.current.toggle()
        }
      } else if (event.key === 'ArrowRight') {
        event.preventDefault()
        latest.current.by(span)
      } else if (event.key === 'ArrowLeft') {
        event.preventDefault()
        latest.current.by(-span)
      }
    }
    window.addEventListener('keydown', pressed)
    return () => window.removeEventListener('keydown', pressed)
  }, [])
}
