import { type KeyboardEvent, useState } from 'react'
import styles from '../../styles/admin.module.css'

interface Asked {
  what: string
  act: () => void
}

export function useConfirm() {
  const [asked, setAsked] = useState<Asked | null>(null)
  function ask(what: string, act: () => void) {
    setAsked({ what, act })
  }
  function cancel() {
    setAsked(null)
  }
  function confirm() {
    asked?.act()
    setAsked(null)
  }
  function onKeyDown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      cancel()
    }
  }
  const question = asked && (
    <div className={styles.confirmCover}>
      <div role="alertdialog" aria-modal="true" aria-label="Confirm the change" className={styles.confirm} onKeyDown={onKeyDown}>
        <p>{asked.what}</p>
        <div className={styles.actions}>
          <button type="button" onClick={confirm}>
            Confirm
          </button>
          <button type="button" autoFocus onClick={cancel}>
            Cancel
          </button>
        </div>
      </div>
    </div>
  )
  return { ask, question }
}
