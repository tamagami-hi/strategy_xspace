import type { ReactNode } from 'react'
import styles from '../../styles/login.module.css'

export function AuthCard({ label, title, children }: { label: string; title: string; children: ReactNode }) {
  return (
    <section className={styles.page} aria-label={label}>
      <div className={styles.card}>
        <div className={styles.brand}>
          <span className={styles.mark} aria-hidden="true">
            S
          </span>
          <h1>StrategySpace</h1>
        </div>
        <h2>{title}</h2>
        {children}
      </div>
    </section>
  )
}
