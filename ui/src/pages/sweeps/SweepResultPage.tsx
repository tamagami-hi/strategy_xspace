import { Link, useParams } from '@tanstack/react-router'
import { ACTIVE } from '../../api/queries/runs'
import { useStrategyAccess } from '../../api/queries/strategies'
import { useSweep, useTrials } from '../../api/queries/sweeps'
import type { Sweep, Trial } from '../../api/types/sweeps'
import { counted, partOf } from '../../format/counts'
import { AnalyseSweepAgain } from '../../results/RequestAnalysis'
import styles from '../../styles/runs.module.css'
import { MetricCell } from '../runs/runColumns'
import { IsItReal } from './IsItReal'
import { objectiveOf, objectiveText } from './objectives'
import { SurfaceSection } from './SurfaceSection'
import { SweepAnalysis } from './SweepAnalysis'
import { parametersText } from './trialText'
import { TrialTable } from './TrialTable'
import { WindowsSection } from './WindowsSection'

const DONE = 'done'

function kindText(sweep: Sweep) {
  const search = sweep.search === 'random' ? 'random search' : 'grid search'
  return sweep.kind === 'walk_forward' ? `Walk-forward, ${search}` : `${search[0].toUpperCase()}${search.slice(1)}`
}

function summaryText(sweep: Sweep) {
  const objective = objectiveOf(sweep.objective)
  const ranked = objective ? objectiveText(objective) : sweep.objective
  return `${kindText(sweep)} by ${ranked}: ${sweep.status}, ${partOf(sweep.trials_done, sweep.trials_total, 'trials')}`
}

function BestTrial({ trial, objective }: { trial: Trial; objective: string }) {
  return (
    <div role="group" aria-label="Best trial" className={styles.tile}>
      <span className={styles.note}>Best trial</span>
      <span>
        Trial {trial.trial_index}: {parametersText(trial.parameters)}
      </span>
      <strong>
        <MetricCell metric={trial.metrics?.[objective]} basis={objectiveOf(objective)?.basis ?? ''} />
      </strong>
      <Link to="/runs/$id" params={{ id: trial.run_id }}>
        Open the run
      </Link>
    </div>
  )
}

function lifetimeText(trials: number | null) {
  return trials === null
    ? "The strategy's lifetime trial count is not known yet; the deflated Sharpe ratio counts every trial"
    : `The strategy has ${counted(trials, 'trials')} in its lifetime; the deflated Sharpe ratio counts every one`
}

function Trials({ sweep }: { sweep: Sweep }) {
  const trials = useTrials(sweep.id, ACTIVE.includes(sweep.status))
  if (trials.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {trials.error.message}
      </p>
    )
  }
  if (!trials.data) {
    return <p className={styles.note}>Reading the trials…</p>
  }
  return (
    <>
      <TrialTable sweep={sweep} trials={trials.data} />
      {sweep.kind === 'walk_forward' && <WindowsSection trials={trials.data} sweep={sweep} />}
    </>
  )
}

function AnalyseAgain({ sweep }: { sweep: Sweep }) {
  const access = useStrategyAccess(sweep.strategy.id)
  return access === 'owner' && sweep.status === DONE ? <AnalyseSweepAgain sweep={sweep.id} /> : null
}

export function SweepResultPage() {
  const { id } = useParams({ from: '/signed/sweeps/$id' })
  const sweep = useSweep(id)
  if (sweep.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {sweep.error.message}
      </p>
    )
  }
  if (!sweep.data) {
    return <p className={styles.note}>Reading the sweep…</p>
  }
  const detail = sweep.data
  return (
    <section className={styles.page} aria-label="Sweep result">
      <h2>
        Sweep of {detail.strategy.name}, version {detail.strategy.version}
      </h2>
      <p className={styles.view}>{summaryText(detail)}</p>
      <p className={styles.note}>Each figure is a trial's base view; a trial opens as a run, where it can be adjusted</p>
      <p role="note" className={styles.warning}>
        {lifetimeText(detail.lifetime_trials)}
      </p>
      {detail.best_trial && <BestTrial trial={detail.best_trial} objective={detail.objective} />}
      <Trials sweep={detail} />
      <IsItReal sweep={detail} />
      <SurfaceSection sweep={detail} />
      <SweepAnalysis id={detail.analysis_id} sweepStatus={detail.status} walkForward={detail.kind === 'walk_forward'} />
      <AnalyseAgain sweep={detail} />
    </section>
  )
}
