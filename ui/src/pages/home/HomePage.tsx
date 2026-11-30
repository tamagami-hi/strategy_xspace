import { Link, useNavigate } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import { isFirstRead } from '../../api/queries/firstRead'
import { useAdminMarket, useServiceHealth, useUsage } from '../../api/queries/home'
import { useActiveJobs, useFinishedJobs, useRunList, useSharedRuns } from '../../api/queries/runs'
import { useMarketStatus } from '../../api/queries/session'
import { useStrategies, useUnderlyings } from '../../api/queries/strategies'
import { useSweepList } from '../../api/queries/sweeps'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/home.module.css'
import { analysesOf, jobNames } from '../jobs/jobNames'
import { PageHeader } from '../shell/PageHeader'
import { Activity } from './Activity'
import { AdminCard } from './AdminCard'
import { DataAndMarket } from './DataAndMarket'
import { DataCalendar } from './DataCalendar'
import { LatestResult } from './LatestResult'
import { RecentResults, recentRows } from './RecentResults'
import { RecentStrategies } from './RecentStrategies'

function useHomeReads(admin: boolean) {
  const reads = {
    active: useActiveJobs(),
    finished: useFinishedJobs(),
    runs: useRunList(),
    sweeps: useSweepList(),
    shared: useSharedRuns(),
    strategies: useStrategies(),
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
  const { active, finished, runs, sweeps, shared, strategies, reading } = useHomeReads(admin)
  if (reading) {
    return <p className={styles.note}>Reading the home…</p>
  }
  const [activeJobs, finishedJobs] = [active.data?.items, finished.data?.items]
  const analyses = activeJobs && finishedJobs ? analysesOf([...activeJobs, ...finishedJobs]) : undefined
  const names = jobNames({ runs: runs.data, sweeps: sweeps.data, analyses })
  return (
    <>
      <div className={styles.top}>
        <LatestResult runs={runs.data ?? []} />
        <DataAndMarket admin={admin} />
      </div>
      <DataCalendar />
      <div className={styles.cards}>
        <RecentResults rows={recentRows(runs.data ?? [], sweeps.data ?? [], shared.data ?? [])}>
          <ReadFailure what="The runs" query={runs} />
          <ReadFailure what="The sweeps" query={sweeps} />
          <ReadFailure what="The shared runs" query={shared} />
        </RecentResults>
        <div className={styles.activity}>
          <ReadFailure what="The running and queued jobs" query={active} />
          <ReadFailure what="The finished jobs" query={finished} />
          <Activity active={activeJobs ?? []} finished={finishedJobs ?? []} names={names} now={Date.now()} />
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
