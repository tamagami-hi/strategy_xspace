import { type ReactNode, useRef } from 'react'
import { useRoomBelow } from '../../components/useRoomBelow'
import styles from '../../styles/admin.module.css'

export function WideTable({ label, children }: { label?: string; children: ReactNode }) {
  const holder = useRef<HTMLDivElement>(null)
  useRoomBelow(holder, false)
  return (
    <div ref={holder} className={styles.wide}>
      <table className={styles.table} aria-label={label}>
        {children}
      </table>
    </div>
  )
}
