import { useEffect, useRef } from 'react'
import type { ReplayMoves } from './useReplayMoves'

const MINUTE = 60
const CANDLES_WITH_SHIFT = 5
const TYPED_IN =
  'input, select, textarea, [contenteditable="true"], [role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"], [role="tablist"]'
const PRESSED = 'button, a'
const SLID = 'input[type="range"]'

function isIn(target: EventTarget | null, what: string) {
  return target instanceof Element && target.closest(what) !== null
}

export function keySpans(step: number) {
  return step > 1 ? { plain: step, shifted: step * CANDLES_WITH_SHIFT } : { plain: 1, shifted: MINUTE }
}

export function useKeys(moves: Pick<ReplayMoves, 'toggle' | 'by'>, step = 1, isOn = true) {
  const latest = useRef(moves)
  const spans = useRef(keySpans(step))
  useEffect(() => {
    latest.current = moves
    spans.current = keySpans(step)
  })
  useEffect(() => {
    if (!isOn) {
      return undefined
    }
    const pressed = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) {
        return
      }
      const slides = isIn(event.target, SLID)
      if (isIn(event.target, TYPED_IN) && !(slides && event.key === ' ')) {
        return
      }
      const span = event.shiftKey ? spans.current.shifted : spans.current.plain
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
  }, [isOn])
}
