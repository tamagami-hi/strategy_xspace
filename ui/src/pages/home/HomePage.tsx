import { Link, useNavigate } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import { useAnalysisList } from '../../api/queries/analysisList'
import { isFirstRead } from '../../api/queries/firstRead'
import { useAdminMarket, useServiceHealth, useUsage } from '../../api/queries/home'
import { useJobs, useRunList, useSharedRuns } from '../../api/queries/runs'
import { useMarketStatus } from '../../api/queries/session'
import { useStrategies, useUnderlyings } from '../../api/queries/strategies'
import { useSweepList } from '../../api/queries/sweeps'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/home.module.css'
import { subjectNames } from '../analyses/subjectNames'
import { PageHeader } from '../shell/PageHeader'
import { sweepName } from '../sweeps/sweepName'
import { Activity, type Names } from './Activity'
import { AdminCard } from './AdminCard'
import { DataAndMarket } from './DataAndMarket'
import { LatestResult } from './LatestResult'
import { RecentResults, recentRows } from './RecentResults'
import { RecentStrategies } from './RecentStrategies'

function useHomeReads(admin: boolean) {
  const reads = {
    jobs: useJobs(),
    runs: useRunList(),
    sweeps: useSweepList(),
    shared: useSharedRuns(),
    strategies: useStrategies(),
    analyses: useAnalysisList(),
  }
  const shown = [
    ...Object.values(reads),
    useMarketStatus(true),
    useUnderlyings(),
    useAdminMarket(admin),
    useUsage(admin),
    useServiceHealth(admin),
  ]
  return { ...reads, reading: shown.some(isFirstRead) }
}

function HomeCards({ admin }: { admin: boolean }) {
  const { jobs, runs, sweeps, shared, strategies, analyses, reading } = useHomeReads(admin)
  if (reading) {
    return <p className={styles.note}>Reading the home…</p>
  }
  const names: Names = {
    of: new Map([
      ...(runs.data ?? []).map((run) => [run.id, run.name] as const),
      ...(sweeps.data ?? []).map((sweep) => [sweep.id, sweepName(sweep)] as const),
      ...(analyses.data ?? []).map((analysis) => [analysis.id, subjectNames(analysis)] as const),
    ]),
    read: { run: runs.data !== undefined, sweep: sweeps.data !== undefined, analysis: analyses.data !== undefined },
  }
  return (
    <>
      <div className={styles.top}>
        <LatestResult runs={runs.data ?? []} />
        <DataAndMarket admin={admin} />
      </div>
      <div className={styles.cards}>
        <RecentResults rows={recentRows(runs.data ?? [], sweeps.data ?? [], shared.data ?? [])}>
          <ReadFailure what="The runs" query={runs} />
          <ReadFailure what="The sweeps" query={sweeps} />
          <ReadFailure what="The shared runs" query={shared} />
        </RecentResults>
        <div className={styles.activity}>
          <ReadFailure what="The jobs" query={jobs} />
          <ReadFailure what="The analyses" query={analyses} />
          <Activity jobs={jobs.data?.items ?? []} names={names} now={Date.now()} />
        </div>
        <div>
          <ReadFailure what="The strategies" query={strategies} />
          <RecentStrategies strategies={strategies.data?.items ?? []} />
        </div>
        {admin && <AdminCard />}
      </div>
    </>
  )
}

export function HomePage() {
  const navigate = useNavigate()
  const admin = useMe().data?.user.role === 'admin'
  return (
    <section className={styles.page} aria-label="Home">
      <PageHeader
        title="Home"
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
      <HomeCards admin={admin} />
    </section>
  )
}
