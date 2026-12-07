import { type ReactNode, useRef } from 'react'
import { useRoomBelow } from '../../components/useRoomBelow'
import styles from '../../styles/admin.module.css'

export function WideTable({ label, empty, children }: { label?: string; empty?: string; children: ReactNode }) {
  const holder = useRef<HTMLDivElement>(null)
  useRoomBelow(holder, false)
  return (
    <div ref={holder} className={styles.wide}>
      {empty === undefined ? (
        <table className={styles.table} aria-label={label}>
          {children}
        </table>
      ) : (
        <p className={styles.note}>{empty}</p>
      )}
    </div>
  )
}
