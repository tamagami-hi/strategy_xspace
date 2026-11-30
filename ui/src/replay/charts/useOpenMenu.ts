import { type RefObject, useEffect, useRef, useState } from 'react'

export function useOpenMenu(): { open: boolean; setOpen: (open: boolean) => void; held: RefObject<HTMLDivElement | null> } {
  const [open, setOpen] = useState(false)
  const held = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!open) {
      return undefined
    }
    const away = (event: PointerEvent) => {
      if (!held.current?.contains(event.target as Node)) {
        setOpen(false)
      }
    }
    const key = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setOpen(false)
      }
    }
    document.addEventListener('pointerdown', away)
    window.addEventListener('keydown', key)
    return () => {
      document.removeEventListener('pointerdown', away)
      window.removeEventListener('keydown', key)
    }
  }, [open])

  return { open, setOpen, held }
}
