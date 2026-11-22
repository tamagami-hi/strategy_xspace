import type { ReactNode } from 'react'
import styles from '../styles/steady.module.css'

export function Reserved({ until, children }: { until: boolean; children: ReactNode }) {
  return (
    <span className={until ? styles.reserved : styles.shown} aria-hidden={until || undefined} inert={until}>
      {children}
    </span>
  )
}
