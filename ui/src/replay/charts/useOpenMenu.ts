import { type RefObject, useEffect, useRef, useState } from 'react'

export function useOpenMenu(): { open: boolean; setOpen: (open: boolean) => void; held: RefObject<HTMLDivElement | null> } {
  const [open, setOpen] = useState(false)
  const held = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!open) {
      return undefined
    }
    const away = (event: Event) => {
      if (!held.current?.contains(event.target as Node)) {
        setOpen(false)
      }
    }
    const key = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setOpen(false)
        held.current?.querySelector('button')?.focus()
      }
    }
    document.addEventListener('pointerdown', away)
    document.addEventListener('focusin', away)
    window.addEventListener('keydown', key)
    return () => {
      document.removeEventListener('pointerdown', away)
      document.removeEventListener('focusin', away)
      window.removeEventListener('keydown', key)
    }
  }, [open])

  return { open, setOpen, held }
}
