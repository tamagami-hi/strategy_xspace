import type { ReactNode } from 'react'
import styles from '../../styles/admin.module.css'

export function WideTable({ label, children }: { label?: string; children: ReactNode }) {
  return (
    <div className={styles.wide}>
      <table className={styles.table} aria-label={label}>
        {children}
      </table>
    </div>
  )
}
