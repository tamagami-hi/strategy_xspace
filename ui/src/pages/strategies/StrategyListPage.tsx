import { Link } from '@tanstack/react-router'
import { useStrategies } from '../../api/queries/strategies'
import styles from '../../styles/admin.module.css'

export function StrategyListPage() {
  const strategies = useStrategies()
  const rows = strategies.data?.items ?? []
  return (
    <section className={styles.page} aria-label="Strategies">
      <h2>Your strategies</h2>
      <Link to="/strategies/new">New strategy</Link>
      {strategies.isError && (
        <p role="alert" className={styles.problem}>
          {strategies.error.message}
        </p>
      )}
      <table className={styles.table}>
        <thead>
          <tr>
            <th>Name</th>
            <th>Latest version</th>
            <th>Runs</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.id}>
              <td>{row.name}</td>
              <td>{row.latest_version}</td>
              <td>{row.runs}</td>
              <td>
                <Link to="/runs/new" search={{ strategy: row.id, version: row.latest_version }}>
                  Set up a run of {row.name}
                </Link>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  )
}
