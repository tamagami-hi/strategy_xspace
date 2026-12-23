import { useEffect, useState } from 'react'
import { cancelPath, useCancelJob, useJobs } from '../../api/queries/runs'
import type { JobRow } from '../../api/types/runs'
import { type ListFilter, ListView } from '../../components/ListView'
import { Menu } from '../../components/Menu'
import type { Column } from '../../components/VirtualTable'
import { MoreIcon } from '../../components/icons'
import { countText, partOf } from '../../format/counts'
import { spanText } from '../../format/duration'
import { istDateTime, istTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { Problems } from '../admin/Problems'
import { PageHeader } from '../shell/PageHeader'
import { ReadFailure } from '../../components/ReadFailure'
import { type JobNames, JobSubject, jobTitle, subjectOf, useJobNames } from './jobNames'

const MS_PER_SECOND = 1_000
const NO_JOBS: JobRow[] = []

const KINDS: Record<string, string> = {
  builder_run: 'Run',
  analysis: 'Analysis',
  market_read: 'Market read',
  market_scan: 'Market scan',
  sweep: 'Sweep',
  walk_forward: 'Walk-forward',
  transcode: 'Transcode',
  lot_refresh: 'Lot refresh',
  rate_import: 'Rate import',
}

const REASONS: Record<string, string> = {
  requeued_at_open: 'requeued at the open',
  awaiting_scan: "waits for the day's scan",
}

export function kindName(kind: string) {
  return KINDS[kind] ?? kind
}

export function progressText(job: JobRow) {
  const progress = job.progress
  if (progress?.trials_total !== undefined) {
    const trials = partOf(progress.trials_done ?? 0, progress.trials_total, 'trials')
    const running = progress.trials_running ?? 0
    if (running === 0 || progress.days_total === undefined) {
      return trials
    }
    return `${trials}; ${countText(running)} running, ${partOf(progress.days_done ?? 0, progress.days_total, 'days')}`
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

const FILTERS: readonly ListFilter<JobRow>[] = [
  { name: 'Running', keeps: (job) => job.status === 'running' || job.status === 'claimed' },
  { name: 'Queued', keeps: (job) => job.status === 'queued' },
  { name: 'Done', keeps: (job) => job.status === 'done' },
  { name: 'Failed or cancelled', keeps: (job) => job.status === 'failed' || job.status === 'cancelled' },
]

function nameOf(job: JobRow, names: JobNames) {
  const found = subjectOf(job)
  return found ? (names.of.get(found[0]) ?? '') : ''
}

function searchText(job: JobRow, names: JobNames) {
  const title = job.target.analysis_id === undefined ? '' : jobTitle(job)
  return [kindName(job.kind), title, nameOf(job, names), job.status, noteOf(job)].join(' ')
}

export function JobsPage() {
  const jobs = useJobs()
  const cancel = useCancelJob()
  const read = jobs.data?.items ?? NO_JOBS
  const names = useJobNames(read)
  const ready = jobs.data !== undefined && names.settled
  const [shown, setShown] = useState(false)
  useEffect(() => {
    if (ready) {
      setShown(true)
    }
  }, [ready])
  const showing = shown || ready
  const rows = showing ? read : NO_JOBS
  const actions: Column<JobRow> = {
    key: 'actions',
    header: '',
    rem: 4.5,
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
  }
  const columns: Column<JobRow>[] = [
    { key: 'kind', header: 'Kind', rem: 8.5, text: 'line', cell: (job) => kindName(job.kind) },
    { key: 'of', header: 'Of', rem: 17, text: 'wrap', cell: (job) => <JobSubject job={job} names={names} /> },
    { key: 'status', header: 'Status', rem: 6.5, text: 'line', cell: (job) => job.status },
    { key: 'progress', header: 'Progress', rem: 12, text: 'line', cell: progressText },
    { key: 'created', header: 'Created', rem: 10, cell: (job) => istDateTime(job.created_ts) },
    { key: 'started', header: 'Started', rem: 10, cell: (job) => timeOr(job.started_ts, 'not started') },
    { key: 'finished', header: 'Finished', rem: 10, cell: (job) => timeOr(job.finished_ts, 'not finished') },
    { key: 'duration', header: 'Duration', rem: 7.5, cell: (job) => durationText(job, Date.now()) },
    { key: 'note', header: 'Note', rem: 14, text: 'wrap', cell: noteOf },
    actions,
  ]
  return (
    <section className={styles.page} aria-label="Jobs">
      <PageHeader title="Jobs" />
      <ReadFailure what="The jobs" query={jobs} />
      <Problems error={cancel.error} />
      <div className={styles.listPanel}>
        <ListView
          keep="list:jobs"
          label="Jobs"
          columns={columns}
          rows={rows}
          rowKey={(job) => job.job_id}
          searchText={(job) => searchText(job, names)}
          filters={FILTERS}
          empty={showing || jobs.isError ? 'No job yet' : 'Reading the jobs…'}
        />
      </div>
    </section>
  )
}
