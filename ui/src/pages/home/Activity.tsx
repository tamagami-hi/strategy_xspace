import { Link } from '@tanstack/react-router'
import { ACTIVE } from '../../api/queries/runs'
import type { JobRow } from '../../api/types/runs'
import { Card } from '../../components/Card'
import { istDate, istDateTime, istTime } from '../../format/time'
import styles from '../../styles/home.module.css'
import { REMOVED } from '../analyses/subjectNames'
import { Subject, kindName, noteOf, progressText } from '../jobs/JobsPage'

const FINISHED_SHOWN = 4

export interface Names {
  of: ReadonlyMap<string, string>
  read: { run: boolean; sweep: boolean; analysis: boolean }
}

function removedText(job: JobRow, { read }: Names) {
  const { run_id: run, sweep_id: sweep, analysis_id: analysis } = job.target
  if (ACTIVE.includes(job.status)) {
    return null
  }
  if (run) {
    return read.run ? REMOVED.run : null
  }
  if (sweep) {
    return read.sweep ? REMOVED.sweep : null
  }
  return analysis && read.analysis ? REMOVED.analysis : null
}

function Named({ job, names }: { job: JobRow; names: Names }) {
  const { run_id: run, sweep_id: sweep, analysis_id: analysis } = job.target
  const name = [run, sweep, analysis].map((id) => id && names.of.get(id)).find(Boolean)
  if (run && name) {
    return (
      <Link to="/runs/$id" params={{ id: run }}>
        {name}
      </Link>
    )
  }
  if (sweep && name) {
    return (
      <Link to="/sweeps/$id" params={{ id: sweep }}>
        {name}
      </Link>
    )
  }
  if (analysis && name) {
    return (
      <Link to="/analyses/$id" params={{ id: analysis }}>
        Analysis of {name}
      </Link>
    )
  }
  return removedText(job, names) ?? <Subject job={job} />
}

function What({ job, names }: { job: JobRow; names: Names }) {
  return (
    <>
      {job.target.analysis_id === undefined && <span className={styles.kind}>{kindName(job.kind)}</span>}
      <Named job={job} names={names} />
    </>
  )
}

function whenText(ts: number, now: number) {
  return istDate(ts) === istDate(now) ? istTime(ts) : istDateTime(ts)
}

function finishedLately(jobs: JobRow[]) {
  return jobs
    .filter((job): job is JobRow & { finished_ts: number } => typeof job.finished_ts === 'number')
    .toSorted((left, right) => right.finished_ts - left.finished_ts)
    .slice(0, FINISHED_SHOWN)
}

export function Activity({ jobs, names, now }: { jobs: JobRow[]; names: Names; now: number }) {
  const active = jobs.filter((job) => ACTIVE.includes(job.status))
  const finished = finishedLately(jobs)
  return (
    <Card title="Activity" actions={<Link to="/jobs">Jobs</Link>}>
      {active.length === 0 ? (
        <p className={styles.note}>Nothing is running or queued. A run, sweep or analysis you start waits here.</p>
      ) : (
        <ul className={styles.strip} aria-label="Running and queued">
          {active.map((job) => (
            <li key={job.job_id}>
              <What job={job} names={names} />
              <span data-status={job.status} className={styles.status}>
                {job.status}
              </span>
              <span className={styles.note}>{[progressText(job), noteOf(job)].filter(Boolean).join(' · ')}</span>
            </li>
          ))}
        </ul>
      )}
      <h3 className={styles.subhead}>Finished lately</h3>
      {finished.length === 0 ? (
        <p className={styles.note}>No job has finished yet.</p>
      ) : (
        <ol className={styles.timeline} aria-label="Finished lately">
          {finished.map((job) => (
            <li key={job.job_id}>
              <time className={styles.when} dateTime={new Date(job.finished_ts).toISOString()}>
                {whenText(job.finished_ts, now)}
              </time>
              <span className={styles.what}>
                <What job={job} names={names} />
              </span>
              <span className={styles.ended} data-status={job.status}>
                {job.status}
              </span>
            </li>
          ))}
        </ol>
      )}
    </Card>
  )
}
