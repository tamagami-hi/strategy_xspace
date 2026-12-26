import { ratesKey, useSend } from '../../api/queries/admin'
import type { RateRow } from '../../api/types'
import type { RateImportState } from '../../api/types/admin'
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

function Standing({ row, state }: { row: RateRow; state: RateImportState | undefined }) {
  const verified = row.verified === null ? null : `Verified by ${row.verified.by.username}`
  if (state?.agree.includes(row.id)) {
    const agrees = "Agrees with RBI's figures"
    return <span>{verified === null ? agrees : `${agrees}. ${verified}`}</span>
  }
  const differs = state?.disagreements.some((found) => found.kind === 'same_date' && found.row_id === row.id)
  return (
    <>
      {differs && <span className={styles.badge}>Differs from RBI&apos;s figures</span>}
      {verified && <span>{verified}</span>}
      {state && !differs && !verified && <span className={styles.note}>Not checked</span>}
    </>
  )
}

function canVerify(row: RateRow, state: RateImportState | undefined) {
  const agrees = state?.agree.includes(row.id) ?? false
  return row.verified === null && (!agrees || row.source === 'rbi_import')
}

export function RateRows({ rows, read, state }: { rows: RateRow[]; read: boolean; state: RateImportState | undefined }) {
  const { ask, question } = useConfirm()
  const verify = useSend<RateRow, RateRow>(
    'POST',
    (row) => `/api/v1/admin/risk-free-rates/${row.id}/verify`,
    () => ({}),
    [ratesKey],
  )
  function askToVerify(row: RateRow) {
    const checked = 'you have checked it yourself against what RBI announced'
    ask(`Verify the repo rate ${row.rate_pct}% from ${row.effective_from}: ${checked}.`, () => verify.mutate(row))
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
              <td>
                <span className={styles.standing}>
                  <Standing row={row} state={state} />
                  {canVerify(row, state) && (
                    <button type="button" aria-label={`Verify the rate from ${row.effective_from}`} onClick={() => askToVerify(row)}>
                      Verify
                    </button>
                  )}
                </span>
              </td>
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
