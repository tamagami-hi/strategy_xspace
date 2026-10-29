import { useHealth } from '../../api/queries/health'
import styles from '../../styles/home.module.css'

export function HomePage() {
  const health = useHealth()
  if (health.isPending) {
    return <p className={styles.note}>Checking the service…</p>
  }
  if (health.isError) {
    return <p className={styles.problem}>Service unreachable</p>
  }
  return (
    <section className={styles.health} aria-label="Service health">
      <p>Service: {health.data.status}</p>
      <p>Database: {health.data.db}</p>
      <p className={styles.note}>Version {health.data.version}</p>
    </section>
  )
}
