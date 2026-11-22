import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useStrategies } from '../../api/queries/strategies'
import styles from '../../styles/admin.module.css'
import { PageHeader } from '../shell/PageHeader'

export function StrategyListPage() {
  const [archived, setArchived] = useState(false)
  const strategies = useStrategies(archived)
  const rows = strategies.data?.items ?? []
  return (
    <section className={styles.page} aria-label="Strategies">
      <PageHeader
        title="Strategies"
        actions={
          <Link to="/strategies/new" data-variant="primary">
            New strategy
          </Link>
        }
      />
      <label>
        <input type="checkbox" checked={archived} onChange={(event) => setArchived(event.target.checked)} />
        Show archived
      </label>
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
              <td>
                <Link to="/strategies/$id" params={{ id: row.id }}>
                  {row.name}
                </Link>
                {row.archived && <small> archived</small>}
                {row.copied_from && <small> from {row.copied_from.owner_username ?? 'an account now gone'}</small>}
              </td>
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
