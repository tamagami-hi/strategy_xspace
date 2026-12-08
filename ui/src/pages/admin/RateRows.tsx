import { ratesKey, useSend } from '../../api/queries/admin'
import type { RateRow } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Panel } from './Panel'
import { Problems } from './Problems'
import { WideTable } from './WideTable'

const TITLE = 'The RBI repo rate'

export function sourceText(row: RateRow) {
  if (row.source === 'rbi_import') {
    return 'RBI import'
  }
  return `Admin: ${row.entered_by?.username ?? 'unknown'}`
}

export function RateRows({ rows, read }: { rows: RateRow[]; read: boolean }) {
  const { ask, question } = useConfirm()
  const verify = useSend<RateRow, RateRow>('POST', (row) => `/api/v1/admin/risk-free-rates/${row.id}/verify`, () => ({}), [ratesKey])
  function verified(row: RateRow) {
    if (row.verified !== null) {
      return `Verified by ${row.verified.by.username}`
    }
    if (row.source !== 'rbi_import') {
      return ''
    }
    return (
      <span className={styles.tools}>
        <span className={styles.badge}>Unverified</span>
        <button
          type="button"
          aria-label={`Verify the rate from ${row.effective_from}`}
          onClick={() => ask(`Verify the imported repo rate ${row.rate_pct}% from ${row.effective_from}.`, () => verify.mutate(row))}
        >
          Verify
        </button>
      </span>
    )
  }
  return (
    <Panel title={TITLE}>
      <WideTable label={TITLE} empty={read && rows.length === 0 ? 'No rate is entered' : undefined}>
        <thead>
          <tr>
            <th>From</th>
            <th className={styles.figure}>Rate</th>
            <th>Source</th>
            <th>Verified</th>
            <th>Note</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.id}>
              <td>{row.effective_from}</td>
              <td className={styles.figure}>{row.rate_pct}%</td>
              <td>{sourceText(row)}</td>
              <td>{verified(row)}</td>
              <td>{row.note ?? ''}</td>
            </tr>
          ))}
        </tbody>
      </WideTable>
      <Problems error={verify.error} />
      {question}
    </Panel>
  )
}
