import { Link } from '@tanstack/react-router'
import { cancelPath, useCancelJob, useJobs } from '../../api/queries/runs'
import type { JobRow } from '../../api/types/runs'
import { type ListFilter, ListView } from '../../components/ListView'
import { Menu } from '../../components/Menu'
import type { Column } from '../../components/VirtualTable'
import { MoreIcon } from '../../components/icons'
import { partOf } from '../../format/counts'
import { spanText } from '../../format/duration'
import { istDateTime, istTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { Problems } from '../admin/Problems'
import { PageHeader } from '../shell/PageHeader'
import { ReadFailure } from '../../components/ReadFailure'

const MS_PER_SECOND = 1_000

const KINDS: Record<string, string> = {
  builder_run: 'Run',
  analysis: 'Analysis',
  market_read: 'Market read',
  registry_check: 'Registry check',
  sweep: 'Sweep',
  walk_forward: 'Walk-forward',
  transcode: 'Transcode',
  lot_refresh: 'Lot refresh',
}

const REASONS: Record<string, string> = {
  requeued_at_open: 'requeued at the open',
  awaiting_registration: "waits for the day's registration",
}

export function kindName(kind: string) {
  return KINDS[kind] ?? kind
}

export function progressText(job: JobRow) {
  const progress = job.progress
  if (progress?.trials_total !== undefined) {
    return partOf(progress.trials_done ?? 0, progress.trials_total, 'trials')
  }
  if (!progress || progress.days_total === undefined) {
    return ''
  }
  if (job.status === 'done' && progress.days_traded !== undefined) {
    return `${partOf(progress.days_traded, progress.days_total, 'days')} traded`
  }
  return partOf(progress.days_done ?? 0, progress.days_total, 'days')
}

export function noteOf(job: JobRow) {
  if (job.status !== 'queued') {
    return job.error ?? ''
  }
  const why = job.reason === null ? undefined : REASONS[job.reason]
  const held = job.starts_after_ts === null ? undefined : `starts after ${istTime(job.starts_after_ts)}`
  return [why, held].filter((part) => part !== undefined).join(', ') || (job.error ?? '')
}

export function durationText(job: JobRow, now: number) {
  const end = job.finished_ts ?? (job.status === 'running' ? now : null)
  return job.started_ts === null || end === null ? '' : spanText((end - job.started_ts) / MS_PER_SECOND)
}

function timeOr(ts: number | null, absent: string) {
  return ts === null ? absent : istDateTime(ts)
}

export function Subject({ job }: { job: JobRow }) {
  const { run_id: run, sweep_id: sweep, analysis_id: analysis } = job.target
  if (run) {
    return (
      <Link to="/runs/$id" params={{ id: run }}>
        {job.status === 'done' ? 'Results' : 'The run'}
      </Link>
    )
  }
  if (sweep) {
    return (
      <Link to="/sweeps/$id" params={{ id: sweep }}>
        The sweep
      </Link>
    )
  }
  return analysis ? (
    <Link to="/analyses/$id" params={{ id: analysis }}>
      The analysis
    </Link>
  ) : null
}

export const JOB_SUMMARY: Column<JobRow>[] = [
  { key: 'kind', header: 'Kind', cell: (job) => kindName(job.kind) },
  { key: 'of', header: 'Of', cell: (job) => <Subject job={job} /> },
  { key: 'status', header: 'Status', cell: (job) => job.status },
  { key: 'progress', header: 'Progress', cell: progressText },
]
export const JOB_NOTE: Column<JobRow> = { key: 'note', header: 'Note', cell: noteOf }

const FILTERS: readonly ListFilter<JobRow>[] = [
  { name: 'Running', keeps: (job) => job.status === 'running' || job.status === 'claimed' },
  { name: 'Queued', keeps: (job) => job.status === 'queued' },
  { name: 'Done', keeps: (job) => job.status === 'done' },
  { name: 'Failed or cancelled', keeps: (job) => job.status === 'failed' || job.status === 'cancelled' },
]

function searchText(job: JobRow) {
  return [kindName(job.kind), job.status, noteOf(job)].join(' ')
}

export function JobsPage() {
  const jobs = useJobs()
  const cancel = useCancelJob()
  const columns: Column<JobRow>[] = [
    ...JOB_SUMMARY,
    { key: 'created', header: 'Created', cell: (job) => istDateTime(job.created_ts) },
    { key: 'started', header: 'Started', cell: (job) => timeOr(job.started_ts, 'not started') },
    { key: 'finished', header: 'Finished', cell: (job) => timeOr(job.finished_ts, 'not finished') },
    { key: 'duration', header: 'Duration', cell: (job) => durationText(job, Date.now()) },
    JOB_NOTE,
    {
      key: 'actions',
      header: '',
      end: true,
      cell: (job) => {
        const path = cancelPath(job)
        return (
          path && (
            <Menu
              label={`Actions for the ${kindName(job.kind).toLowerCase()} of ${istDateTime(job.created_ts)}`}
              button={<MoreIcon />}
              items={[{ label: 'Cancel', danger: true, onSelect: () => cancel.mutate(path) }]}
            />
          )
        )
      },
    },
  ]
  return (
    <section className={styles.page} aria-label="Jobs">
      <PageHeader title="Jobs" />
      <ReadFailure what="The jobs" query={jobs} />
      <Problems error={cancel.error} />
      <div className={styles.listPanel}>
        <ListView
          label="Jobs"
          columns={columns}
          rows={jobs.data?.items ?? []}
          rowKey={(job) => job.job_id}
          searchText={searchText}
          filters={FILTERS}
          empty="No job yet"
        />
      </div>
    </section>
  )
}
