import { type ReactNode, useEffect, useId, useState } from 'react'
import styles from '../styles/components.module.css'
import { HelpIcon } from './icons'

export interface TipTrigger {
  'aria-describedby': string
  onMouseEnter: () => void
  onMouseLeave: () => void
  onFocus: () => void
  onBlur: () => void
}

export function Tooltip({ text, children }: { text: string; children: (trigger: TipTrigger) => ReactNode }) {
  const id = useId()
  const [shown, setShown] = useState(false)
  useEffect(() => {
    if (!shown) {
      return
    }
    function hide(event: KeyboardEvent) {
      if (event.key === 'Escape') {
        setShown(false)
      }
    }
    document.addEventListener('keydown', hide)
    return () => document.removeEventListener('keydown', hide)
  }, [shown])
  const show = () => setShown(true)
  const hide = () => setShown(false)
  return (
    <span className={styles.tipHost}>
      {children({ 'aria-describedby': id, onMouseEnter: show, onMouseLeave: hide, onFocus: show, onBlur: hide })}
      <span id={id} role="tooltip" className={styles.tip} data-shown={shown || undefined}>
        {text}
      </span>
    </span>
  )
}

export function HelpTip({ about, text }: { about: string; text: string }) {
  return (
    <Tooltip text={text}>
      {(trigger) => (
        <button
          type="button"
          data-variant="ghost"
          className={styles.helpTip}
          aria-label={`About ${about}`}
          {...trigger}
        >
          <HelpIcon />
        </button>
      )}
    </Tooltip>
  )
}
