import { type RefObject, useLayoutEffect } from 'react'

const GAP_REM = 0.25
const FALLBACK_ROOT = 16

function rootFont() {
  return Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || FALLBACK_ROOT
}

function placed(trigger: DOMRect, list: DOMRect, align: 'start' | 'end') {
  const rem = rootFont()
  const gap = GAP_REM * rem
  const below = trigger.bottom + gap
  const above = trigger.top - gap - list.height
  const fitsBelow = below + list.height <= window.innerHeight
  const top = fitsBelow || above < 0 ? below : above
  const wanted = align === 'end' ? trigger.right - list.width : trigger.left
  const left = Math.max(gap, Math.min(wanted, window.innerWidth - list.width - gap))
  return { top: `${top / rem}rem`, left: `${left / rem}rem` }
}

export function useMenuPlace(
  trigger: RefObject<HTMLElement | null>,
  list: RefObject<HTMLElement | null>,
  open: boolean,
  align: 'start' | 'end',
) {
  useLayoutEffect(() => {
    if (!open) {
      return
    }
    function place() {
      if (trigger.current && list.current) {
        const { top, left } = placed(trigger.current.getBoundingClientRect(), list.current.getBoundingClientRect(), align)
        list.current.style.top = top
        list.current.style.left = left
      }
    }
    place()
    window.addEventListener('scroll', place, true)
    window.addEventListener('resize', place)
    return () => {
      window.removeEventListener('scroll', place, true)
      window.removeEventListener('resize', place)
    }
  }, [trigger, list, open, align])
}
