import { marketKey, useSend } from '../../api/queries/admin'
import type { JobEnded, ScanKind, ScanState as Scan } from '../../api/types/admin'
import { countText } from '../../format/counts'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Problems } from './Problems'

const KINDS: [ScanKind, string][] = [
  ['archive_chain', 'Archive option chains'],
  ['archive_matrix', 'Archive matrices'],
  ['candle', 'Candle files'],
]

function LastScan({ scan }: { scan: JobEnded | null }) {
  if (scan === null) {
    return <p>No market scan has run yet</p>
  }
  if (scan.status === 'failed') {
    return (
      <p role="alert" className={styles.problem}>
        The last market scan failed: {scan.error}
      </p>
    )
  }
  return (
    <p>
      Last scan {istDateTime(scan.finished_ts)}: {scan.status}
    </p>
  )
}

function Counts({ scan }: { scan: Scan }) {
  return (
    <table className={styles.table} aria-label="Source-days scanned">
      <thead>
        <tr>
          <th>Kind</th>
          <th className={styles.figure}>Accepted</th>
          <th className={styles.figure}>Refused</th>
          <th className={styles.figure}>Left out</th>
        </tr>
      </thead>
      <tbody>
        {KINDS.map(([kind, name]) => (
          <tr key={kind}>
            <td>{name}</td>
            <td className={styles.figure}>{countText(scan.source_days[kind].accepted)}</td>
            <td className={styles.figure}>{countText(scan.source_days[kind].refused)}</td>
            <td className={styles.figure}>{countText(scan.source_days[kind].left_out)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  )
}

export function ScanState({ scan }: { scan: Scan | null }) {
  const { ask, question } = useConfirm()
  const queue = useSend<undefined, { job_id: string }>(
    'POST',
    () => '/api/v1/admin/market/market-scan',
    () => undefined,
    [marketKey],
  )
  function start() {
    ask('Queue a market scan. It is held while the session is open.', () => queue.mutate(undefined))
  }
  return (
    <fieldset className={styles.panel}>
      <legend>Market scan</legend>
      {scan === null ? (
        <p>No archive is configured</p>
      ) : (
        <>
          <Counts scan={scan} />
          <LastScan scan={scan.last_scan} />
        </>
      )}
      <div className={styles.tools}>
        <button type="button" disabled={scan === null || queue.isPending} onClick={start}>
          Queue a market scan
        </button>
        {scan === null && <p className={styles.note}>A scan needs the archive.</p>}
      </div>
      <Problems error={queue.error} />
      {queue.isSuccess && <p role="status">The market scan is queued; it waits if the session is open</p>}
      {question}
    </fieldset>
  )
}
