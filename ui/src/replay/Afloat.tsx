import { type ReactNode, type RefObject, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react'
import { CloseIcon } from '../components/icons'
import styles from '../styles/replayAfloat.module.css'

export const NOTICE_MS = 8_000

export function useFading(said: string | number | null, onFaded: () => void) {
  const faded = useEffectEvent(onFaded)
  useEffect(() => {
    if (said === null) {
      return undefined
    }
    const waiting = setTimeout(faded, NOTICE_MS)
    return () => clearTimeout(waiting)
  }, [said])
}

export function useDismissal(shown: boolean) {
  const [dismissed, setDismissed] = useState(false)
  if (dismissed && !shown) {
    setDismissed(false)
  }
  return { open: shown && !dismissed, dismiss: () => setDismissed(true) }
}

function useFocusPassed(after: RefObject<HTMLElement | null>) {
  const box = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const held = box.current
    return () => {
      if (held?.contains(document.activeElement)) {
        after.current?.focus()
      }
    }
  }, [after])
  return box
}

interface DismissibleProps {
  name: string
  after: RefObject<HTMLElement | null>
  onDismiss: () => void
  className?: string
  children: ReactNode
}

export function Dismissible({ name, after, onDismiss, className = styles.dismissible, children }: DismissibleProps) {
  const box = useFocusPassed(after)
  const label = `Hide ${name}`
  return (
    <div ref={box} className={className}>
      {children}
      <button type="button" data-variant="ghost" aria-label={label} title={label} onClick={onDismiss}>
        <CloseIcon />
      </button>
    </div>
  )
}

export function Notice({ text, ...rest }: Omit<DismissibleProps, 'className' | 'children'> & { text: string }) {
  return (
    <Dismissible {...rest}>
      <p role="status" className={styles.notice}>
        {text}
      </p>
    </Dismissible>
  )
}
