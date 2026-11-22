import type { UseQueryResult } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import type { Key, ReactNode } from 'react'
import { useHealth } from '../../api/queries/health'
import { ACTIVE, useJobs, useRunList, useSharedRuns } from '../../api/queries/runs'
import { useStrategies } from '../../api/queries/strategies'
import type { StrategySummary } from '../../api/types'
import type { RunSummary, SharedRun } from '../../api/types/runs'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { istDateTime } from '../../format/time'
import health from '../../styles/home.module.css'
import styles from '../../styles/runs.module.css'
import { JOB_NOTE, JOB_SUMMARY } from '../jobs/JobsPage'
import { RUN_NAME, RUN_STATUS, headlineColumns } from '../runs/runColumns'
import { SHARED_RUN } from '../shared/SharedWithMePage'
import { PageHeader } from '../shell/PageHeader'

const LAST_RUNS = 10
const RECENT_STRATEGIES = 5

const RUN_COLUMNS = [RUN_NAME, ...RUN_STATUS, ...headlineColumns<RunSummary>()]
const SHARED_COLUMNS = [...SHARED_RUN, ...headlineColumns<SharedRun>()]
const JOB_COLUMNS = [...JOB_SUMMARY, JOB_NOTE]
const STRATEGY_COLUMNS: Column<StrategySummary>[] = [
  {
    key: 'name',
    header: 'Strategy',
    cell: (row) => (
      <Link to="/strategies/$id" params={{ id: row.id }}>
        {row.name}
      </Link>
    ),
  },
  { key: 'version', header: 'Latest version', cell: (row) => row.latest_version },
  { key: 'runs', header: 'Runs', cell: (row) => row.runs },
  { key: 'edited', header: 'Edited', cell: (row) => istDateTime(row.updated_ts) },
]

function List<Row>({
  title,
  query,
  rows,
  columns,
  rowKey,
  empty,
  more,
}: {
  title: string
  query: UseQueryResult<unknown>
  rows: Row[]
  columns: Column<Row>[]
  rowKey: (row: Row) => Key
  empty: string
  more?: ReactNode
}) {
  return (
    <section className={styles.group} aria-label={title}>
      <h3>{title}</h3>
      {query.isError && (
        <p role="alert" className={styles.problem}>
          {query.error.message}
        </p>
      )}
      {query.isSuccess && <VirtualTable label={title} columns={columns} rows={rows} rowKey={rowKey} empty={empty} />}
      {more}
    </section>
  )
}

function ActiveJobs() {
  const jobs = useJobs()
  const rows = (jobs.data?.items ?? []).filter((job) => ACTIVE.includes(job.status))
  return (
    <List
      title="Running and queued"
      query={jobs}
      rows={rows}
      columns={JOB_COLUMNS}
      rowKey={(job) => job.job_id}
      empty="Nothing is running or queued"
      more={<Link to="/jobs">Every job</Link>}
    />
  )
}

function LastRuns() {
  const runs = useRunList()
  return (
    <List
      title="Last ten runs"
      query={runs}
      rows={(runs.data ?? []).slice(0, LAST_RUNS)}
      columns={RUN_COLUMNS}
      rowKey={(run) => run.id}
      empty="No run yet"
      more={<Link to="/runs">Every run</Link>}
    />
  )
}

function SharedRuns() {
  const shared = useSharedRuns()
  return (
    <List
      title="Shared with you"
      query={shared}
      rows={(shared.data ?? []).slice(0, LAST_RUNS)}
      columns={SHARED_COLUMNS}
      rowKey={(run) => run.run_id}
      empty="Nothing is shared with you"
    />
  )
}

function RecentStrategies() {
  const strategies = useStrategies()
  const rows = (strategies.data?.items ?? []).toSorted((left, right) => right.updated_ts - left.updated_ts)
  return (
    <List
      title="Edited most recently"
      query={strategies}
      rows={rows.slice(0, RECENT_STRATEGIES)}
      columns={STRATEGY_COLUMNS}
      rowKey={(row) => row.id}
      empty="No strategy yet"
    />
  )
}

function Health() {
  const service = useHealth()
  if (service.isPending) {
    return <p className={health.note}>Checking the service…</p>
  }
  if (service.isError) {
    return <p className={health.problem}>Service unreachable</p>
  }
  return (
    <section className={health.health} aria-label="Service health">
      <p>Service: {service.data.status}</p>
      <p>Database: {service.data.db}</p>
      <p className={health.note}>Version {service.data.version}</p>
    </section>
  )
}

export function HomePage() {
  const navigate = useNavigate()
  return (
    <section className={styles.page} aria-label="Home">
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
      <ActiveJobs />
      <LastRuns />
      <SharedRuns />
      <RecentStrategies />
      <Health />
    </section>
  )
}
