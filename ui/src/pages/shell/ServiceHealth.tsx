import { useHealth } from '../../api/queries/health'
import { Card } from '../../components/Card'
import styles from '../../styles/home.module.css'

export function ServiceHealth() {
  const service = useHealth()
  if (service.isPending) {
    return <p className={styles.note}>Checking the service…</p>
  }
  if (service.isError) {
    return <p className={styles.problem}>Service unreachable</p>
  }
  return (
    <Card title="Service health">
      <ul className={styles.health}>
        <li>Service: {service.data.status}</li>
        <li>Database: {service.data.db}</li>
        <li className={styles.mono}>Version {service.data.version}</li>
      </ul>
    </Card>
  )
}
