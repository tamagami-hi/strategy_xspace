import { type ReactNode, useRef } from 'react'
import { createPortal } from 'react-dom'
import styles from '../styles/overlays.module.css'
import { CloseIcon } from './icons'
import { overlayRoot } from './overlayRoot'
import { useFocusTrap } from './useFocusTrap'

export function Drawer({
  label,
  side = 'right',
  wide = false,
  open,
  onClose,
  children,
}: {
  label: string
  side?: 'left' | 'right'
  wide?: boolean
  open: boolean
  onClose: () => void
  children: ReactNode
}) {
  const panel = useRef<HTMLDivElement>(null)
  useFocusTrap(panel, open, onClose)
  if (!open) {
    return null
  }
  return createPortal(
    <div className={styles.overlay} onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        className={styles.drawer}
        data-side={side}
        data-wide={wide || undefined}
      >
        <div className={styles.drawerHead}>
          <h2>{label}</h2>
          <button type="button" data-variant="ghost" aria-label="Close" onClick={onClose}>
            <CloseIcon />
          </button>
        </div>
        <div className={styles.drawerBody}>{children}</div>
      </div>
    </div>,
    overlayRoot(),
  )
}
