import type { ReactNode } from 'react'
import styles from '../styles/summary.module.css'

export function PlainTable({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className={styles.scrolls}>
      <table className={styles.plain} aria-label={label}>
        {children}
      </table>
    </div>
  )
}
