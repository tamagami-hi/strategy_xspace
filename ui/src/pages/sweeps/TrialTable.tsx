import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import type { Sweep, Trial } from '../../api/types/sweeps'
import { Choose } from '../../builder/fields'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import styles from '../../styles/runs.module.css'
import { MetricCell } from '../runs/runColumns'
import { objectiveOf } from './objectives'
import { PURGE_HEADER, purgedText } from './purgeText'

const ORDERS = [
  ['highest first', 'highest first'],
  ['lowest first', 'lowest first'],
] as const
type Order = (typeof ORDERS)[number][0]

type MetricColumn = [key: string, label: string, basis: string]

const HEADLINES: MetricColumn[] = [
  ['net_pnl', 'Net P&L', 'days'],
  ['trades', 'Trades', ''],
  ['win_rate', 'Win rate', 'trades'],
  ['max_drawdown', 'Maximum drawdown', 'days'],
]
const METRIC = 'metric:'
const PARAMETER = 'param:'
const TRIAL = 'trial'

function metricsShown(objective: string) {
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

export function sortedTrials(trials: Trial[], key: string, order: Order) {
  const sign = order === 'lowest first' ? 1 : -1
  return trials.toSorted((left, right) => {
    const [a, b] = [sortValue(left, key), sortValue(right, key)]
    if (a === null || b === null) {
      return Number(a === null) - Number(b === null)
    }
    return sign * (typeof a === 'number' && typeof b === 'number' ? a - b : String(a).localeCompare(String(b)))
  })
}

function columnsOf(sweep: Sweep, metrics: MetricColumn[]) {
  const walkForward: Column<Trial>[] = [
    { key: 'window', header: 'Window', cell: (trial) => trial.window },
    { key: 'sample', header: 'Sample', cell: (trial) => (trial.is_oos ? 'out' : 'in') },
    { key: 'purged', header: PURGE_HEADER, cell: purgedText },
  ]
  const columns: Column<Trial>[] = [
    { key: 'trial', header: 'Trial', cell: (trial) => trial.trial_index },
    ...(sweep.kind === 'walk_forward' ? walkForward : []),
    ...Object.keys(sweep.parameters).map((name) => ({
      key: `param-${name}`,
      header: name,
      cell: (trial: Trial) => trial.parameters[name],
    })),
    ...metrics.map(([key, header, basis]) => ({
      key,
      header,
      cell: (trial: Trial) => <MetricCell metric={trial.metrics?.[key]} basis={basis} />,
    })),
    {
      key: 'run',
      header: 'Run',
      cell: (trial) => (
        <Link to="/runs/$id" params={{ id: trial.run_id }}>
          Open
        </Link>
      ),
    },
  ]
  return columns
}

export function TrialTable({ sweep, trials }: { sweep: Sweep; trials: Trial[] }) {
  const metrics = metricsShown(sweep.objective)
  const minimise = objectiveOf(sweep.objective)?.direction === 'minimise'
  const [sort, setSort] = useState(`${METRIC}${sweep.objective}`)
  const [order, setOrder] = useState<Order>(minimise ? 'lowest first' : 'highest first')
  const choices = [
    [TRIAL, 'Trial'] as const,
    ...Object.keys(sweep.parameters).map((name) => [`${PARAMETER}${name}`, name] as const),
    ...metrics.map(([key, label]) => [`${METRIC}${key}`, label] as const),
  ]
  return (
    <section className={styles.group} aria-label="The trials">
      <h3>The trials</h3>
      <div className={styles.fields}>
        <Choose label="Sort by" value={sort} options={choices} onChange={setSort} />
        <Choose label="Order" value={order} options={ORDERS} onChange={setOrder} />
      </div>
      <VirtualTable
        label="Trials"
        columns={columnsOf(sweep, metrics)}
        rows={sortedTrials(trials, sort, order)}
        rowKey={(trial) => trial.trial_index}
        empty="No trial is finished yet"
      />
    </section>
  )
}
