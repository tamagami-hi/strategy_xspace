import { Outlet } from '@tanstack/react-router'
import styles from '../../styles/shell.module.css'

export function AppShell() {
  return (
    <div className={styles.shell}>
      <header className={styles.topBar}>
        <h1 className={styles.title}>StrategySpace</h1>
      </header>
      <main className={styles.content}>
        <Outlet />
      </main>
    </div>
  )
}
