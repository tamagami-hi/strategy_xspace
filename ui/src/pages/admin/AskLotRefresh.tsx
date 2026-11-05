import { marketKey, meKey, useSend } from '../../api/queries/admin'
import { useWatchedJob } from '../../api/queries/watchedJob'
import type { AdminJob, LotRefresh } from '../../api/types/admin'
import { istTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Problems } from './Problems'

const QUEUED = 'The lot refresh is queued'

function activeText(job: AdminJob) {
  if (job.status !== 'queued') {
    return 'The lot refresh is running'
  }
  return job.starts_after_ts === null ? QUEUED : `${QUEUED}, starts after ${istTime(job.starts_after_ts)}`
}

function watchedText(job: AdminJob | null | undefined, lastStatus: string | undefined) {
  if (job === undefined) {
    return QUEUED
  }
  if (job !== null) {
    return activeText(job)
  }
  return lastStatus === 'done' ? 'The lot refresh is done' : null
}

export function AskLotRefresh({ refresh }: { refresh: LotRefresh }) {
  const { ask, question } = useConfirm()
  const request = useSend<undefined, { job_id: string }>(
    'POST',
    () => '/api/v1/admin/market/lot-refresh',
    () => undefined,
    [],
  )
  const asked = request.data?.job_id ?? null
  const watched = useWatchedJob(asked, [marketKey, meKey])
  const ended = watched.data === null
  const text = asked === null ? null : watchedText(watched.data, refresh.last?.status)
  function start() {
    ask("Queue a lot refresh from the broker's public master. It is held while the session is open.", () =>
      request.mutate(undefined),
    )
  }
  return (
    <>
      <div className={styles.tools}>
        <button
          type="button"
          disabled={!refresh.configured || request.isPending || (asked !== null && !ended)}
          onClick={start}
        >
          Queue a lot refresh
        </button>
        {!refresh.configured && <p className={styles.note}>A refresh needs SSP_LOT_MASTER_URL.</p>}
      </div>
      <Problems error={request.error ?? watched.error} />
      {text !== null && <p role="status">{text}</p>}
      {question}
    </>
  )
}
