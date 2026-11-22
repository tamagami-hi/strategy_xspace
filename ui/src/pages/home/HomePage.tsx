import type { UseQueryResult } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { isFirstRead } from '../../api/queries/firstRead'
import { useEquity } from '../../api/queries/results'
import { ACTIVE, useJobs, useRunList, useSharedRuns } from '../../api/queries/runs'
import { useStrategies } from '../../api/queries/strategies'
import type { RunSummary } from '../../api/types/runs'
import { Sparkline } from '../../charts/Sparkline'
import { Card } from '../../components/Card'
import { istDateTime } from '../../format/time'
import { HEADLINE } from '../../results/categories'
import { metricTiles } from '../../results/tileViews'
import styles from '../../styles/home.module.css'
import { noteOf, progressText, kindName, Subject } from '../jobs/JobsPage'
import { PageHeader } from '../shell/PageHeader'
import { newSince, seenShared } from '../shared/SharedWithMePage'

const LATEST_RESULTS = 6
const RECENT_STRATEGIES = 5

function Failed({ query }: { query: UseQueryResult<unknown> }) {
  return query.isError ? (
    <p role="alert" className={styles.problem}>
      {query.error.message}
    </p>
  ) : null
}

function ActiveJobs() {
  const jobs = useJobs()
  const rows = (jobs.data?.items ?? []).filter((job) => ACTIVE.includes(job.status))
  return (
    <Card title="Running and queued" actions={<Link to="/jobs">Every job</Link>}>
      <Failed query={jobs} />
      {jobs.isSuccess && rows.length === 0 && <p className={styles.note}>Nothing is running or queued</p>}
      {rows.length > 0 && (
        <ul className={styles.strip} aria-label="Running and queued">
          {rows.map((job) => (
            <li key={job.job_id}>
              <span className={styles.kind}>{kindName(job.kind)}</span>
              <Subject job={job} />
              <span data-status={job.status} className={styles.status}>
                {job.status}
              </span>
              <span className={styles.note}>{[progressText(job), noteOf(job)].filter(Boolean).join(' · ')}</span>
            </li>
          ))}
        </ul>
      )}
    </Card>
  )
}

function ResultCard({ run }: { run: RunSummary }) {
  const equity = useEquity(run.id, 'base', true)
  const values = (equity.data?.points ?? []).map((point) => point.equity_paise)
  return (
    <article className={styles.result} aria-label={run.name}>
      <div className={styles.resultHead}>
        <Link to="/runs/$id" params={{ id: run.id }} className={styles.resultName}>
          {run.name}
        </Link>
        <span className={styles.note}>
          {run.strategy.name}, version {run.strategy.version} · {run.date_from} to {run.date_to}
        </span>
      </div>
      <Sparkline label={`Equity of ${run.name}`} values={values} />
      {run.metrics ? (
        <dl className={styles.numbers}>
          {metricTiles(HEADLINE, run.metrics).map((tile) => (
            <div key={tile.label}>
              <dt>{tile.label}</dt>
              <dd data-tone={tile.tone}>{tile.value}</dd>
            </div>
          ))}
        </dl>
      ) : (
        <p className={styles.note}>No metrics yet</p>
      )}
    </article>
  )
}

function LatestResults() {
  const runs = useRunList()
  const done = (runs.data ?? []).filter((run) => run.status === 'done').slice(0, LATEST_RESULTS)
  return (
    <Card title="Latest results" description="Each run's base view" actions={<Link to="/runs">Every run</Link>}>
      <Failed query={runs} />
      {runs.isSuccess && done.length === 0 && <p className={styles.note}>No run yet</p>}
      {done.length > 0 && (
        <div className={styles.results}>
          {done.map((run) => (
            <ResultCard key={run.id} run={run} />
          ))}
        </div>
      )}
    </Card>
  )
}

function Listed({ label, children }: { label: string; children: ReactNode }) {
  return (
    <ul className={styles.list} aria-label={label}>
      {children}
    </ul>
  )
}

function SharedNew() {
  const shared = useSharedRuns()
  const fresh = newSince(shared.data ?? [], seenShared())
  return (
    <Card title="Shared with you" description="New since your last visit" actions={<Link to="/shared">Everything shared</Link>}>
      <Failed query={shared} />
      {shared.isSuccess && fresh.length === 0 && <p className={styles.note}>Nothing new is shared with you</p>}
      {fresh.length > 0 && (
        <Listed label="Shared with you">
          {fresh.map((run) => (
            <li key={run.run_id}>
              <Link to="/runs/$id" params={{ id: run.run_id }}>
                {run.name}
              </Link>
              <span className={styles.note}>
                from {run.owner.username}, {istDateTime(run.shared_ts)}
              </span>
            </li>
          ))}
        </Listed>
      )}
    </Card>
  )
}

function RecentStrategies() {
  const strategies = useStrategies()
  const rows = (strategies.data?.items ?? []).toSorted((left, right) => right.updated_ts - left.updated_ts)
  return (
    <Card title="Edited most recently" actions={<Link to="/strategies">Every strategy</Link>}>
      <Failed query={strategies} />
      {strategies.isSuccess && rows.length === 0 && <p className={styles.note}>No strategy yet</p>}
      {rows.length > 0 && (
        <Listed label="Edited most recently">
          {rows.slice(0, RECENT_STRATEGIES).map((row) => (
            <li key={row.id}>
              <Link to="/strategies/$id" params={{ id: row.id }}>
                {row.name}
              </Link>
              <span className={styles.note}>
                version {row.latest_version} · {istDateTime(row.updated_ts)}
              </span>
            </li>
          ))}
        </Listed>
      )}
    </Card>
  )
}

export function HomePage() {
  const navigate = useNavigate()
  const reading = [useJobs(), useRunList(), useSharedRuns(), useStrategies()].some(isFirstRead)
  return (
    <section className={styles.page} aria-label="Overview">
      <PageHeader
        title="Overview"
        actions={
          <>
            <button type="button" onClick={() => void navigate({ to: '/runs/new', search: { strategy: '' } })}>
              New run
            </button>
            <Link to="/strategies/new" data-variant="primary">
              New strategy
            </Link>
          </>
        }
      />
      {reading ? (
        <p className={styles.note}>Reading the overview…</p>
      ) : (
        <>
          <ActiveJobs />
          <LatestResults />
          <div className={styles.pair}>
            <RecentStrategies />
            <SharedNew />
          </div>
        </>
      )}
    </section>
  )
}
