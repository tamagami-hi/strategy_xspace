import { type ReactNode, createContext, useContext } from 'react'
import { createPortal } from 'react-dom'
import styles from '../../styles/shell.module.css'

export const HeaderSlot = createContext<HTMLElement | null>(null)

export function PageHeader({ title, meta, actions }: { title: ReactNode; meta?: ReactNode; actions?: ReactNode }) {
  const slot = useContext(HeaderSlot)
  const header = (
    <div className={styles.pageHeader}>
      <div className={styles.pageTitle}>
        <h1>{title}</h1>
        {meta && <div className={styles.pageMeta}>{meta}</div>}
      </div>
      {actions && <div className={styles.pageActions}>{actions}</div>}
    </div>
  )
  return slot ? createPortal(header, slot) : header
}
