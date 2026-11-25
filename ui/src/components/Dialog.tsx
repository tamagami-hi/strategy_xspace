import { type ReactNode, useId, useRef } from 'react'
import { createPortal } from 'react-dom'
import styles from '../styles/overlays.module.css'
import { CloseIcon } from './icons'
import { overlayRoot } from './overlayRoot'
import { useFocusTrap } from './useFocusTrap'

export function Dialog({
  title,
  label,
  open,
  onClose,
  alert = false,
  children,
  actions,
}: {
  title: string
  label?: string
  open: boolean
  onClose: () => void
  alert?: boolean
  children: ReactNode
  actions?: ReactNode
}) {
  const box = useRef<HTMLDivElement>(null)
  const heading = useId()
  useFocusTrap(box, open, onClose)
  if (!open) {
    return null
  }
  return createPortal(
    <div className={styles.cover} onMouseDown={(event) => !alert && event.target === event.currentTarget && onClose()}>
      <div
        ref={box}
        role={alert ? 'alertdialog' : 'dialog'}
        aria-modal="true"
        aria-label={label}
        aria-labelledby={label ? undefined : heading}
        className={styles.dialog}
      >
        <div className={styles.dialogHead}>
          <h2 id={heading}>{title}</h2>
          {!alert && (
            <button type="button" data-variant="ghost" aria-label="Close" onClick={onClose}>
              <CloseIcon />
            </button>
          )}
        </div>
        <div className={styles.dialogBody}>{children}</div>
        {actions && <div className={styles.dialogActions}>{actions}</div>}
      </div>
    </div>,
    overlayRoot(),
  )
}
