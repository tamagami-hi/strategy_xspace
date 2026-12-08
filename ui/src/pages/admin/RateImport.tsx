import { meKey, rateImportKey, ratesKey, useSend } from '../../api/queries/admin'
import { useWatchedJob } from '../../api/queries/watchedJob'
import type { RateImportRun, RateImportState } from '../../api/types/admin'
import { percentOfPpb } from '../../format/numbers'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Problems } from './Problems'

const HASH_SHOWN = 12

export function importFailedText(failedTs: number, error: string | null) {
  const reason = error === null ? '' : `: ${error}`
  return `failed at ${istDateTime(failedTs)}${reason}. No rate was entered.`
}

function enteredText(count: number) {
  if (count === 0) {
    return 'no row entered'
  }
  return count === 1 ? '1 row entered' : `${count} rows entered`
}

function hashText(hash: string | null) {
  return hash === null ? 'none' : hash.slice(0, HASH_SHOWN)
}

function LastImport({ last }: { last: RateImportRun }) {
  if (last.status === 'failed') {
    return (
      <p role="alert" className={styles.problem}>
        The last import {importFailedText(last.finished_ts, last.error)}
      </p>
    )
  }
  const at = istDateTime(last.finished_ts)
  if (last.summary === null) {
    return (
      <p>
        The last import was {last.status} at {at}
      </p>
    )
  }
  const { newest_week, entered, sha256 } = last.summary
  const week =
    newest_week === null
      ? 'no week read yet'
      : `the newest week ended ${newest_week.week_ended} at ${percentOfPpb(newest_week.rate_ppb)}%`
  return (
    <>
      <p>
        Last read {at}: {week}, {enteredText(entered.length)}
      </p>
      <p className={styles.note}>
        <span className={styles.secret}>changes.json {hashText(sha256.changes)}</span>{' '}
        <span className={styles.secret}>observations.jsonl {hashText(sha256.observations)}</span>
      </p>
    </>
  )
}

export function RateImport({ state }: { state: RateImportState | undefined }) {
  const { ask, question } = useConfirm()
  const request = useSend<undefined, { job_id: string }>('POST', () => '/api/v1/admin/rates/import', () => undefined, [])
  const asked = request.data?.job_id ?? null
  const watched = useWatchedJob(asked, [ratesKey, rateImportKey, meKey])
  const running = (asked !== null && watched.data !== null) || (state?.waiting ?? false)
  const configured = state?.configured ?? false
  return (
    <section className={styles.panel} aria-label="RBI's figures">
      <h2>RBI&apos;s figures</h2>
      {state && !state.configured && <p>The rate import is not configured: it needs SSP_RATES_DIR</p>}
      {state?.configured && state.last === null && <p>No import has read the folder yet</p>}
      {state?.last && <LastImport last={state.last} />}
      {state?.folder_changed && <p>The files on disk have changed since; the next import reads them</p>}
      <div className={styles.tools}>
        <button
          type="button"
          disabled={!configured || request.isPending || running}
          onClick={() => ask("Read RBI's figures from the repo-rate folder now. It is held while the session is open.", () => request.mutate(undefined))}
        >
          Import now
        </button>
      </div>
      {running && <p role="status">An import is waiting</p>}
      <Problems error={request.error ?? watched.error} />
      {question}
    </section>
  )
}
