import { Link } from '@tanstack/react-router'
import type { Trial } from '../../api/types/sweeps'
import { Card } from '../../components/Card'
import { counted } from '../../format/counts'
import { tradeWord } from '../../format/positions'
import { EXCL_BROKERAGE, NOT_YET, TileGrid, type TileView, valueText } from '../../results/Tiles'
import { leftOutLabel } from '../../results/leftOutLabel'
import { tipOf } from '../../results/tips'
import styles from '../../styles/results.module.css'
import { type MetricColumn, metricsShown } from './TrialTable'
import { parametersText } from './trialText'

const OBJECTIVE_LINE = "the sweep's objective"
const SIGNED = new Set(['net_pnl', 'gross_pnl', 'net_pnl_per_lot', 'expectancy_trade', 'expectancy_day', 'avg_day'])

function toneOf(key: string, value: number | null): TileView['tone'] {
  if (!SIGNED.has(key) || typeof value !== 'number' || value === 0) {
    return undefined
  }
  return value > 0 ? 'gain' : 'loss'
}

function tileOf(trial: Trial, [key, label, basis]: MetricColumn, objective: string): TileView {
  const metric = trial.metrics?.[key]
  const brokerage = key === 'net_pnl' && trial.metrics?.labels.includes(EXCL_BROKERAGE)
  const more = [key === objective ? OBJECTIVE_LINE : null, brokerage ? EXCL_BROKERAGE : null]
  const unit = trial.trades_counted ?? 'legs'
  const word = tradeWord(trial)
  const tip = tipOf(key, trial.metrics?.labels, unit)
  if (metric === undefined) {
    return { label, value: NOT_YET, sample: '', more, tip }
  }
  return {
    label,
    value: key === 'trades' ? counted(metric.value, word) : valueText(metric),
    sample: basis === '' ? '' : counted(metric.n, basis === 'trades' ? word : basis),
    more,
    tip,
    tone: toneOf(key, metric.value),
  }
}

export function BestTrial({ trial, objective }: { trial: Trial; objective: string }) {
  const leftOut = leftOutLabel(trial.metrics)
  return (
    <Card
      title="Best trial"
      description={`Trial ${trial.trial_index}: ${parametersText(trial.parameters)}`}
      actions={
        <Link to="/runs/$id" params={{ id: trial.run_id }}>
          Open the run
        </Link>
      }
    >
      {leftOut && <p className={styles.note}>{leftOut}</p>}
      <TileGrid label="The best trial's numbers" views={metricsShown(objective).map((line) => tileOf(trial, line, objective))} />
    </Card>
  )
}
