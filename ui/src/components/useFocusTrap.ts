import { type RefObject, useEffect, useRef } from 'react'

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'

export function focusables(root: HTMLElement) {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)]
}

export function useFocusTrap(ref: RefObject<HTMLElement | null>, active: boolean, onEscape: () => void) {
  const escape = useRef(onEscape)
  useEffect(() => {
    escape.current = onEscape
  })
  useEffect(() => {
    const root = ref.current
    if (!active || !root) {
      return
    }
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null
    const first = root.querySelector<HTMLElement>('[data-autofocus]') ?? focusables(root)[0] ?? root
    first.focus()
    function keep(event: KeyboardEvent) {
      if (!root) {
        return
      }
      if (event.key === 'Escape') {
        event.stopPropagation()
        escape.current()
        return
      }
      if (event.key !== 'Tab') {
        return
      }
      const all = focusables(root)
      if (all.length === 0) {
        event.preventDefault()
        return
      }
      const firstOne = all[0]
      const lastOne = all[all.length - 1]
      if (event.shiftKey && document.activeElement === firstOne) {
        event.preventDefault()
        lastOne.focus()
      } else if (!event.shiftKey && document.activeElement === lastOne) {
        event.preventDefault()
        firstOne.focus()
      }
    }
    root.addEventListener('keydown', keep)
    return () => {
      root.removeEventListener('keydown', keep)
      if (before && document.contains(before)) {
        before.focus()
      }
    }
  }, [ref, active])
}
