import type { LotRefresh, LotRefreshRun } from '../../api/types/admin'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'

function LastRefresh({ last }: { last: LotRefreshRun }) {
  const at = istDateTime(last.finished_ts)
  if (last.status === 'failed') {
    return (
      <p role="alert" className={styles.problem}>
        The daily lot refresh failed at {at}: {last.error}. No lot size changed.
      </p>
    )
  }
  if (last.summary === null) {
    return (
      <p>
        The last daily lot refresh was {last.status} at {at}
      </p>
    )
  }
  const { file_date, added, corrected, unchanged } = last.summary
  return (
    <p>
      Ran {at} on the file of {file_date}: {added} added, {corrected} corrected, {unchanged} unchanged
    </p>
  )
}

export function LotRefreshLine({ refresh }: { refresh: LotRefresh }) {
  return (
    <>
      {!refresh.configured && <p>The daily lot refresh is not configured</p>}
      {refresh.configured && refresh.last === null && <p>The daily lot refresh has not run yet</p>}
      {refresh.last && <LastRefresh last={refresh.last} />}
    </>
  )
}
