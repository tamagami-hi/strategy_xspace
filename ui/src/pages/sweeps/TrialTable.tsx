import { Link } from '@tanstack/react-router'
import type { Sweep, Trial } from '../../api/types/sweeps'
import { Choose } from '../../builder/fields'
import { Card } from '../../components/Card'
import { type ListFilter, ListView } from '../../components/ListView'
import type { Column } from '../../components/VirtualTable'
import { counted } from '../../format/counts'
import { tradeWord } from '../../format/positions'
import styles from '../../styles/sweepResult.module.css'
import { leftOutLabel } from '../../results/leftOutLabel'
import { netBasis } from '../../results/tileViews'
import { MetricCell } from '../runs/runColumns'
import { useKept } from '../shell/kept'
import { COUNTS_TRADES, objectiveOf } from './objectives'
import { PURGE_HEADER, purgedText } from './purgeText'
import { parametersText } from './trialText'

const ORDERS = [
  ['highest first', 'highest first'],
  ['lowest first', 'lowest first'],
] as const
type Order = (typeof ORDERS)[number][0]

export type MetricColumn = readonly [key: string, label: string, basis: string]

const HEADLINES: readonly MetricColumn[] = [
  ['net_pnl', 'Net P&L', 'days'],
  ['trades', 'Trades', ''],
  ['win_rate', 'Win rate', 'trades'],
  ['max_drawdown', 'Maximum drawdown', 'days'],
]
const PARAMETER_REM = 7
const CHAR_REM = 0.5
const PAD_REM = 1.5
const COUNT_REM = 5
const METRIC_REM = 10
const TRADES_REM = 8
const METRIC = 'metric:'
const MIXED = 'Some trials were counted by leg, before whole trades were: a trade figure ranks each trial only against those counted as it was.'
const PARAMETER = 'param:'
const TRIAL = 'trial'

const SAMPLES: readonly ListFilter<Trial>[] = [
  { name: 'In sample', keeps: (trial) => trial.is_oos === false },
  { name: 'Out of sample', keeps: (trial) => trial.is_oos === true },
]

export function metricsShown(objective: string): readonly MetricColumn[] {
  const known = objectiveOf(objective)
  const extra: MetricColumn[] = known && !HEADLINES.some(([key]) => key === objective) ? [[known.key, known.label, known.basis]] : []
  return [...extra, ...HEADLINES]
}

function sortValue(trial: Trial, key: string) {
  if (key === TRIAL) {
    return trial.trial_index
  }
  if (key.startsWith(PARAMETER)) {
    return trial.parameters[key.slice(PARAMETER.length)] ?? null
  }
  return trial.metrics?.[key.slice(METRIC.length)]?.value ?? null
}

function unitOf(trial: Trial) {
  return trial.trades_counted ?? 'legs'
}

function unitRank(trial: Trial, key: string) {
  return COUNTS_TRADES.has(key.slice(METRIC.length)) && unitOf(trial) !== 'positions' ? 1 : 0
}

export function sortedTrials(trials: Trial[], key: string, order: Order) {
  const sign = order === 'lowest first' ? 1 : -1
  return trials.toSorted((left, right) => {
    const ranked = unitRank(left, key) - unitRank(right, key)
    if (ranked !== 0) {
      return ranked
    }
    const [a, b] = [sortValue(left, key), sortValue(right, key)]
    if (a === null || b === null) {
      return Number(a === null) - Number(b === null)
    }
    return sign * (typeof a === 'number' && typeof b === 'number' ? a - b : String(a).localeCompare(String(b)))
  })
}

export const LEFT_OUT_HEADER = 'Positions left out'

export function trialColumns(sweep: Sweep, metrics: readonly MetricColumn[], trials: readonly Trial[] = []) {
  const leavesOut = trials.some((trial) => leftOutLabel(trial.metrics) !== undefined)
  const leftOut: Column<Trial> = {
    key: 'left_out',
    header: LEFT_OUT_HEADER,
    rem: 13,
    text: 'wrap',
    cell: (trial) => leftOutLabel(trial.metrics),
  }
  const walkForward: Column<Trial>[] = [
    { key: 'window', header: 'Window', rem: 5, cell: (trial) => trial.window },
    { key: 'sample', header: 'Sample', rem: 5, text: 'line', cell: (trial) => (trial.is_oos ? 'out' : 'in') },
    { key: 'purged', header: PURGE_HEADER, rem: 9.5, text: 'line', cell: purgedText },
  ]
  const columns: Column<Trial>[] = [
    { key: 'trial', header: 'Trial', rem: 4.5, cell: (trial) => trial.trial_index },
    ...(sweep.kind === 'walk_forward' ? walkForward : []),
    ...Object.keys(sweep.parameters).map((name) => ({
      key: `param-${name}`,
      header: name,
      rem: Math.max(PARAMETER_REM, Math.ceil(name.length * CHAR_REM + PAD_REM)),
      cell: (trial: Trial) => trial.parameters[name],
    })),
    ...metrics.map(([key, header, basis]) => ({
      key,
      header,
      rem: key === 'trades' ? TRADES_REM : basis === '' ? COUNT_REM : METRIC_REM,
      cell: (trial: Trial) =>
        key === 'trades' ? (
          counted(trial.metrics?.trades?.value ?? null, tradeWord(trial))
        ) : (
          <MetricCell
            metric={trial.metrics?.[key]}
            basis={basis === 'trades' ? tradeWord(trial) : basis}
            label={key === 'net_pnl' && trial.metrics ? netBasis(trial.metrics) : undefined}
            toned={key}
          />
        ),
    })),
    ...(leavesOut ? [leftOut] : []),
    {
      key: 'run',
      header: 'Run',
      rem: 4.5,
      cell: (trial) => (
        <Link to="/runs/$id" params={{ id: trial.run_id }}>
          Open
        </Link>
      ),
    },
  ]
  return columns
}

function searchTextOf(trial: Trial) {
  return `Trial ${trial.trial_index} ${parametersText(trial.parameters)}`
}

export function TrialTable({ sweep, trials }: { sweep: Sweep; trials: Trial[] }) {
  const metrics = metricsShown(sweep.objective)
  const minimise = objectiveOf(sweep.objective)?.direction === 'minimise'
  const [sort, setSort] = useKept(`sweep:${sweep.id}:trials:sort`, `${METRIC}${sweep.objective}`)
  const [order, setOrder] = useKept<Order>(`sweep:${sweep.id}:trials:order`, minimise ? 'lowest first' : 'highest first')
  const choices = [
    [TRIAL, 'Trial'] as const,
    ...Object.keys(sweep.parameters).map((name) => [`${PARAMETER}${name}`, name] as const),
    ...metrics.map(([key, label]) => [`${METRIC}${key}`, label] as const),
  ]
  return (
    <Card title="The trials">
      {new Set(trials.map(unitOf)).size > 1 && <p className={styles.mixed}>{MIXED}</p>}
      <ListView
        keep={`sweep:${sweep.id}:trials`}
        label="Trials"
        columns={trialColumns(sweep, metrics, trials)}
        rows={sortedTrials(trials, sort, order)}
        rowKey={(trial) => trial.trial_index}
        searchText={searchTextOf}
        filters={sweep.kind === 'walk_forward' ? SAMPLES : []}
        empty="No trial is finished yet"
        tools={
          <div className={styles.controls}>
            <Choose label="Sort by" value={sort} options={choices} onChange={setSort} />
            <Choose label="Order" value={order} options={ORDERS} onChange={setOrder} />
          </div>
        }
      />
    </Card>
  )
}
