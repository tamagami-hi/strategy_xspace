import { type ReactNode, createContext, useContext } from 'react'
import { createPortal } from 'react-dom'
import styles from '../../styles/shell.module.css'
import { Breadcrumbs } from './Breadcrumbs'
import type { Crumb } from './crumbs'

export const HeaderSlot = createContext<HTMLElement | null>(null)

export const Trail = createContext<readonly Crumb[]>([])

export function PageHeader({
  title,
  meta,
  actions,
  trail,
}: {
  title: ReactNode
  meta?: ReactNode
  actions?: ReactNode
  trail?: readonly Crumb[]
}) {
  const slot = useContext(HeaderSlot)
  const shellTrail = useContext(Trail)
  const crumbs = trail ?? shellTrail
  const header = (
    <div className={styles.pageHeader}>
      <div className={styles.pageTitle}>
        {crumbs.length > 0 && <Breadcrumbs trail={crumbs} />}
        <h1>{title}</h1>
        {meta && <div className={styles.pageMeta}>{meta}</div>}
      </div>
      {actions && <div className={styles.pageActions}>{actions}</div>}
    </div>
  )
  return slot ? createPortal(header, slot) : header
}
