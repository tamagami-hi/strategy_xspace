import { type ReactNode, useEffect, useState } from 'react'
import { CloseIcon } from '../components/icons'
import styles from '../styles/replayAfloat.module.css'
import { useLasting } from './useLasting'

export const NOTICE_MS = 8_000

export function useFading(shown: boolean, onFaded: () => void) {
  const faded = useLasting(shown, NOTICE_MS)
  useEffect(() => {
    if (faded) {
      onFaded()
    }
  }, [faded])
}

export function useDismissal(shown: boolean) {
  const [dismissed, setDismissed] = useState(false)
  if (dismissed && !shown) {
    setDismissed(false)
  }
  return { open: shown && !dismissed, dismiss: () => setDismissed(true) }
}

export function Dismissible({ name, onDismiss, children }: { name: string; onDismiss: () => void; children: ReactNode }) {
  const label = `Hide ${name}`
  return (
    <div className={styles.dismissible}>
      {children}
      <button type="button" data-variant="ghost" aria-label={label} title={label} onClick={onDismiss}>
        <CloseIcon />
      </button>
    </div>
  )
}

export function Notice({ name, text, onDismiss }: { name: string; text: string; onDismiss: () => void }) {
  return (
    <Dismissible name={name} onDismiss={onDismiss}>
      <p role="status" className={styles.notice}>
        {text}
      </p>
    </Dismissible>
  )
}
