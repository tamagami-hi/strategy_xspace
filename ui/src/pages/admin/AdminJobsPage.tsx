import { adminJobsKey, rowsOf, usePages, useSend } from '../../api/queries/admin'
import type { AdminJob, JobCancelled } from '../../api/types/admin'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { kindName, noteOf, progressText } from '../jobs/JobsPage'
import { useConfirm } from './Confirm'
import { More } from './More'
import { Panel } from './Panel'
import { Problems } from './Problems'
import { useKept } from '../shell/kept'

const ACTIVE = ['queued', 'claimed', 'running']
const STATUSES = [...ACTIVE, 'done', 'failed', 'cancelled']
const POLL_MS = 2_000
const ALL_JOBS = '/api/v1/admin/jobs?limit=100'

function isActive(job: AdminJob) {
  return ACTIVE.includes(job.status)
}

function ownerName(job: AdminJob) {
  return job.owner?.username ?? 'system'
}

function jobName(job: AdminJob) {
  return `${job.name ?? kindName(job.kind)} of ${ownerName(job)}`
}

function heldNote(job: AdminJob) {
  return job.status === 'queued' && job.starts_after_ts !== null
    ? `held, starts after ${istDateTime(job.starts_after_ts)}`
    : noteOf(job)
}

function timeText(ts: number | null) {
  return ts === null ? '' : istDateTime(ts)
}

export function AdminJobsPage() {
  const [status, setStatus] = useKept('admin:jobs:status', '')
  const path = status === '' ? ALL_JOBS : `${ALL_JOBS}&status=${status}`
  const pages = usePages<AdminJob>([...adminJobsKey, status], path, (rows) => (rows.some(isActive) ? POLL_MS : false))
  const { ask, question } = useConfirm()
  const cancel = useSend<AdminJob, JobCancelled>(
    'POST',
    (job) => `/api/v1/admin/jobs/${job.job_id}/cancel`,
    () => undefined,
    [adminJobsKey],
  )
  const columns: Column<AdminJob>[] = [
    { key: 'name', header: 'Name', rem: 17, text: 'wrap', cell: (job) => job.name ?? '' },
    { key: 'owner', header: 'Owner', rem: 9, cell: ownerName },
    { key: 'kind', header: 'Kind', rem: 8.5, cell: (job) => kindName(job.kind) },
    { key: 'status', header: 'Status', rem: 6.5, cell: (job) => job.status },
    { key: 'progress', header: 'Progress', rem: 12, cell: progressText },
    { key: 'note', header: 'Note', rem: 12, text: 'wrap', cell: heldNote },
    { key: 'created', header: 'Queued', rem: 10, cell: (job) => timeText(job.created_ts) },
    { key: 'started', header: 'Started', rem: 10, cell: (job) => timeText(job.started_ts) },
    {
      key: 'cancel',
      header: '',
      rem: 6.5,
      cell: (job) =>
        isActive(job) && (
          <button
            type="button"
            aria-label={`Cancel ${jobName(job)}`}
            onClick={() => ask(`Cancel ${jobName(job)}.`, () => cancel.mutate(job))}
          >
            Cancel
          </button>
        ),
    },
  ]
  return (
    <section className={styles.page} aria-label="All jobs">
      <Panel title="All jobs">
        <div className={styles.tools}>
          <label>
            Status
            <select value={status} onChange={(event) => setStatus(event.target.value)}>
              <option value="">every status</option>
              {STATUSES.map((each) => (
                <option key={each}>{each}</option>
              ))}
            </select>
          </label>
        </div>
        <VirtualTable
          label="All jobs"
          fills
          columns={columns}
          rows={rowsOf(pages.data)}
          rowKey={(job) => job.job_id}
          empty="No job is listed"
        />
      </Panel>
      <More pages={pages} noun="jobs" />
      <Problems error={pages.error ?? cancel.error} />
      {cancel.isSuccess && <p role="status">{cancel.data.cancelled ? 'The job is cancelled' : 'The job is asked to stop'}</p>}
      {question}
    </section>
  )
}
