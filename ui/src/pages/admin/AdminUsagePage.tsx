import { Link } from '@tanstack/react-router'
import { useItems, usageKey } from '../../api/queries/admin'
import type { UsageRow } from '../../api/types/admin'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { bytesText } from './format'
import { Panel } from './Panel'
import { WideTable } from './WideTable'
import { ReadFailure } from '../../components/ReadFailure'
import { problemsOf } from './Problems'

function storageText(row: UsageRow) {
  const counted = bytesText(row.storage_bytes)
  return row.storage_known ? counted : `at least ${counted}`
}

export function AdminUsagePage() {
  const usage = useItems<UsageRow>(usageKey, '/api/v1/admin/usage')
  const rows = usage.data?.items ?? []
  return (
    <section className={styles.page} aria-label="Usage">
      <ReadFailure what="The usage" query={usage} alone={problemsOf} />
      <Panel title="Usage">
        <WideTable>
          <thead>
            <tr>
              <th>User</th>
              <th className={styles.figure}>Storage</th>
              <th className={styles.figure}>Runs</th>
              <th className={styles.figure}>Sweeps</th>
              <th className={styles.figure}>Analyses</th>
              <th className={styles.figure}>Running jobs</th>
              <th>Last sign-in</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.user.id}>
                <td>
                  <Link to="/admin/users/$id" params={{ id: row.user.id }}>
                    {row.user.username}
                  </Link>
                </td>
                <td className={styles.figure}>{storageText(row)}</td>
                <td className={styles.figure}>{row.runs}</td>
                <td className={styles.figure}>{row.sweeps}</td>
                <td className={styles.figure}>{row.analyses}</td>
                <td className={styles.figure}>{row.running_jobs}</td>
                <td>{row.last_login_ts === null ? '' : istDateTime(row.last_login_ts)}</td>
              </tr>
            ))}
          </tbody>
        </WideTable>
      </Panel>
      {rows.some((row) => !row.storage_known) && (
        <p className={styles.note}>
          "At least" means a finished item has no counter, so the figure is only what the counters add up to.
        </p>
      )}
    </section>
  )
}
