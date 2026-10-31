import { Link } from '@tanstack/react-router'
import { useCancelRun, useJobs } from '../../api/queries/runs'
import type { Job } from '../../api/types'
import { istTime } from '../../format/time'
import styles from '../../styles/admin.module.css'

const KINDS: Record<string, string> = {
  builder_run: 'Run',
  analysis: 'Analysis',
  registry_check: 'Registry check',
  sweep: 'Sweep',
  walk_forward: 'Walk-forward',
  transcode: 'Transcode',
}

export function kindName(kind: string) {
  return KINDS[kind] ?? kind
}

export function progressText(job: Job) {
  const progress = job.progress
  if (!progress || progress.days_total === undefined) {
    return ''
  }
  if (job.status === 'done' && progress.days_traded !== undefined) {
    return `${progress.days_traded} of ${progress.days_total} days traded`
  }
  return `${progress.days_done ?? 0} of ${progress.days_total} days`
}

export function noteOf(job: Job) {
  if (job.status === 'queued' && job.starts_after_ts !== null) {
    return `starts after ${istTime(job.starts_after_ts)}`
  }
  if (job.reason === 'requeued_at_open') {
    return 'requeued at the open'
  }
  if (job.reason === 'awaiting_registration') {
    return "waits for the day's registration"
  }
  return job.error ?? ''
}

function cancellable(job: Job) {
  return job.kind === 'builder_run' && (job.status === 'queued' || job.status === 'running') && job.target.run_id
}

export function JobsPage() {
  const jobs = useJobs()
  const cancel = useCancelRun()
  const rows = jobs.data?.items ?? []
  return (
    <section className={styles.page} aria-label="Jobs">
      <h2>Your jobs</h2>
      {jobs.isError && (
        <p role="alert" className={styles.problem}>
          {jobs.error.message}
        </p>
      )}
      <table className={styles.table}>
        <thead>
          <tr>
            <th>Kind</th>
            <th>Of</th>
            <th>Status</th>
            <th>Progress</th>
            <th>Note</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.map((job) => (
            <tr key={job.job_id} aria-label={`${kindName(job.kind)} ${job.status}`}>
              <td>{kindName(job.kind)}</td>
              <td>
                {job.kind === 'builder_run' && job.target.run_id ? (
                  <Link to="/runs/$id" params={{ id: job.target.run_id }}>
                    {job.status === 'done' ? 'Results' : 'The run'}
                  </Link>
                ) : (
                  ''
                )}
              </td>
              <td>{job.status}</td>
              <td>{progressText(job)}</td>
              <td>{noteOf(job)}</td>
              <td>
                {cancellable(job) && (
                  <button type="button" onClick={() => cancel.mutate(job.target.run_id ?? '')}>
                    Cancel
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  )
}
