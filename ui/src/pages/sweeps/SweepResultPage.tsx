import { useNavigate, useParams } from '@tanstack/react-router'
import { type ReactNode, useState } from 'react'
import { isGone } from '../../api/gone'
import { useMe } from '../../api/queries/admin'
import { ACTIVE } from '../../api/queries/runs'
import { useSweep, useTrials } from '../../api/queries/sweeps'
import type { Sweep, Trial } from '../../api/types/sweeps'
import { Gone } from '../../components/Gone'
import { RemoveButton } from '../../components/RemoveButton'
import { PendingHeader } from '../../components/PendingHeader'
import { ReadAgain } from '../../components/ReadAgain'
import { StandIns } from '../../components/StandIns'
import { Tabs } from '../../components/Tabs'
import { counted, partOf } from '../../format/counts'
import { joinedStandIns, standInsIn } from '../../format/standIns'
import { ReadOnlyLine } from '../../results/ReadOnlyLine'
import resultStyles from '../../styles/results.module.css'
import styles from '../../styles/sweepResult.module.css'
import { useKept } from '../shell/kept'
import { PageHeader } from '../shell/PageHeader'
import { BestTrial } from './BestTrial'
import { IsItReal } from './IsItReal'
import { objectiveOf, objectiveText } from './objectives'
import { RemoveSweep } from './RemoveSweep'
import { SurfaceSection } from './SurfaceSection'
import { SweepAnalysis } from './SweepAnalysis'
import { TrialTable } from './TrialTable'
import { WindowsSection } from './WindowsSection'

const TABS = [
  ['summary', 'Summary'],
  ['walk-forward', 'Walk-forward'],
  ['real', 'Is it real'],
  ['heatmap', 'Heatmap'],
  ['analysis', 'Analysis'],
] as const

type Tab = (typeof TABS)[number][0]

function tabsOf(sweep: Sweep) {
  return sweep.kind === 'walk_forward' ? TABS : TABS.filter(([tab]) => tab !== 'walk-forward')
}

function kindText(sweep: Sweep) {
  const search = sweep.search === 'random' ? 'random search' : 'grid search'
  return sweep.kind === 'walk_forward' ? `Walk-forward, ${search}` : `${search[0].toUpperCase()}${search.slice(1)}`
}

function summaryText(sweep: Sweep) {
  const objective = objectiveOf(sweep.objective)
  const ranked = objective ? objectiveText(objective) : sweep.objective
  return `${kindText(sweep)} by ${ranked}: ${sweep.status}, ${partOf(sweep.trials_done, sweep.trials_total, 'trials')}`
}

function lifetimeText(trials: number | null) {
  return trials === null
    ? "The strategy's lifetime trial count is not known yet; the deflated Sharpe ratio counts every trial"
    : `The strategy has ${counted(trials, 'trials')} in its lifetime; the deflated Sharpe ratio counts every one`
}

function WithTrials({ sweep, children }: { sweep: Sweep; children: (trials: Trial[]) => ReactNode }) {
  const trials = useTrials(sweep.id, ACTIVE.includes(sweep.status))
  if (trials.data === undefined) {
    return trials.isError ? (
      <p role="alert" className={resultStyles.problem}>
        {trials.error.message}
      </p>
    ) : (
      <p className={resultStyles.note}>Reading the trials…</p>
    )
  }
  return (
    <>
      <ReadAgain what="The trials" query={trials} />
      {children(trials.data)}
    </>
  )
}

function standInsOver(trials: Trial[]) {
  return joinedStandIns(trials.flatMap((trial) => standInsIn(trial.metrics?.labels)))
}

function Summary({ sweep }: { sweep: Sweep }) {
  return (
    <>
      {sweep.best_trial && <BestTrial trial={sweep.best_trial} objective={sweep.objective} />}
      <WithTrials sweep={sweep}>
        {(trials) => (
          <>
            <StandIns notes={standInsOver(trials)} isRun />
            <TrialTable sweep={sweep} trials={trials} />
          </>
        )}
      </WithTrials>
    </>
  )
}

function useOwnsSweep(sweep: Sweep) {
  const me = useMe().data?.user
  return me !== undefined && (me.role !== 'admin' || sweep.owner?.username === me.username)
}

function useOtherOwner(sweep: Sweep) {
  const me = useMe().data?.user
  const owner = sweep.owner?.username
  return me?.role === 'admin' && owner !== undefined && owner !== me.username ? owner : null
}

function OwnerActions({ sweep }: { sweep: Sweep }) {
  const [removing, setRemoving] = useState(false)
  const navigate = useNavigate()
  return (
    <>
      <RemoveButton name="this sweep" onAsk={() => setRemoving(true)} />
      {removing && (
        <RemoveSweep sweep={sweep} onClose={() => setRemoving(false)} onRemoved={() => navigate({ to: '/sweeps' })} />
      )}
    </>
  )
}

function Header({ sweep }: { sweep: Sweep }) {
  const range = sweep.run_fields
  const owner = useOtherOwner(sweep)
  const mine = useOwnsSweep(sweep)
  return (
    <PageHeader
      title={`Sweep of ${sweep.strategy.name}, version ${sweep.strategy.version}`}
      meta={
        <>
          <ReadOnlyLine owner={owner} />
          <span>{summaryText(sweep)}</span>
          {range && (
            <span className={resultStyles.fact}>
              {range.date_from} to {range.date_to}
            </span>
          )}
        </>
      }
      actions={mine && <OwnerActions sweep={sweep} />}
    />
  )
}

function Result({ sweep }: { sweep: Sweep }) {
  const [tab, setTab] = useKept<Tab>(`sweep:${sweep.id}:tab`, 'summary')
  return (
    <>
      <Header sweep={sweep} />
      <div className={styles.lines}>
        <p className={resultStyles.note}>Each figure is a trial's base view; a trial opens as a run, where it can be adjusted</p>
        <p role="note" className={styles.caution}>
          {lifetimeText(sweep.lifetime_trials)}
        </p>
      </div>
      <Tabs label="Sweep result" tabs={tabsOf(sweep)} chosen={tab} onChoose={setTab}>
        {tab === 'summary' && <Summary sweep={sweep} />}
        {tab === 'walk-forward' && (
          <WithTrials sweep={sweep}>{(trials) => <WindowsSection trials={trials} sweep={sweep} />}</WithTrials>
        )}
        {tab === 'real' && <IsItReal sweep={sweep} />}
        {tab === 'heatmap' && <SurfaceSection sweep={sweep} />}
        {tab === 'analysis' && <SweepAnalysis sweep={sweep} />}
      </Tabs>
    </>
  )
}

export function SweepResultPage() {
  const { id } = useParams({ from: '/signed/sweeps/$id' })
  const sweep = useSweep(id)
  if (isGone(sweep.error)) {
    return <Gone what="sweep" />
  }
  if (sweep.data === undefined) {
    return sweep.isError ? (
      <p role="alert" className={resultStyles.problem}>
        {sweep.error.message}
      </p>
    ) : (
      <PendingHeader title="Reading the sweep…" meta actions />
    )
  }
  return (
    <section className={styles.page} aria-label="Sweep result">
      <ReadAgain what="The sweep" query={sweep} />
      <Result sweep={sweep.data} />
    </section>
  )
}
