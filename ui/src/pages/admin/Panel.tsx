import type { ReactNode } from 'react'
import styles from '../../styles/admin.module.css'

export function Panel({
  title,
  count,
  level = 2,
  children,
}: {
  title: ReactNode
  count?: ReactNode
  level?: 2 | 3
  children: ReactNode
}) {
  const Heading = level === 2 ? 'h2' : 'h3'
  return (
    <div className={styles.panel}>
      <div className={styles.panelHead}>
        <Heading>{title}</Heading>
        {count && <span className={styles.count}>{count}</span>}
      </div>
      {children}
    </div>
  )
}

export function Fields({ children }: { children: ReactNode }) {
  return <div className={styles.fields}>{children}</div>
}

export function Submit({ children }: { children: ReactNode }) {
  return <div className={styles.submit}>{children}</div>
}
