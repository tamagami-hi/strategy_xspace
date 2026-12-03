import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import type { Metric, Metrics } from '../../api/types'
import type { RunSummary } from '../../api/types/runs'
import type { Column } from '../../components/VirtualTable'
import { counted } from '../../format/counts'
import { tradeUnit, tradesText } from '../../format/positions'
import { valueText } from '../../results/Tiles'
import { toneOf } from '../../results/tileViews'
import styles from '../../styles/runs.module.css'

const EXCL_BROKERAGE = 'excl. brokerage'

export interface Headlined {
  metrics: Metrics | null
}

interface CellOf {
  metric: Metric | undefined
  basis: string
  label?: string
  toned?: string
}

export function MetricCell({ metric, basis, label, toned }: CellOf): ReactNode {
  if (metric === undefined) {
    return null
  }
  const value = toned ? (
    <span className={styles.value} data-tone={toneOf(toned, metric)}>
      {valueText(metric)}
    </span>
  ) : (
    valueText(metric)
  )
  if (basis === '') {
    return value
  }
  return (
    <>
      {value}
      <span className={styles.basis} data-basis>
        {label && ` ${label},`} {counted(metric.n, basis)}
      </span>
    </>
  )
}

function netLabel(metrics: Metrics) {
  return metrics.labels.includes(EXCL_BROKERAGE) ? EXCL_BROKERAGE : undefined
}

export function headlineColumns<Row extends Headlined>(): Column<Row>[] {
  return [
    {
      key: 'net',
      header: 'Net P&L',
      rem: 11,
      cell: ({ metrics }) => metrics && <MetricCell metric={metrics.net_pnl} basis="days" label={netLabel(metrics)} toned="net_pnl" />,
    },
    { key: 'trades', header: 'Trades', rem: 11, text: 'line', cell: ({ metrics }) => metrics && tradesText(metrics) },
    {
      key: 'win',
      header: 'Win rate',
      rem: 10.5,
      cell: ({ metrics }) => <MetricCell metric={metrics?.win_rate} basis={tradeUnit(metrics)} />,
    },
    {
      key: 'drawdown',
      header: 'Maximum drawdown',
      rem: 10,
      cell: ({ metrics }) => <MetricCell metric={metrics?.max_drawdown} basis="days" />,
    },
    {
      key: 'labels',
      header: 'Notes',
      rem: 16,
      text: 'wrap',
      cell: ({ metrics }) => metrics?.labels.filter((label) => label !== EXCL_BROKERAGE).join('; '),
    },
  ]
}

export const RUN_NAME: Column<RunSummary> = {
  key: 'name',
  header: 'Run',
  rem: 17,
  text: 'wrap',
  cell: (run) => (
    <Link to="/runs/$id" params={{ id: run.id }}>
      {run.name}
    </Link>
  ),
}
export const RUN_STATUS: Column<RunSummary>[] = [
  { key: 'status', header: 'Status', rem: 6.5, text: 'line', cell: (run) => run.status },
  {
    key: 'days',
    header: 'Days done',
    rem: 6.5,
    cell: (run) => (run.days_total === null ? '' : `${run.days_done ?? 0} of ${run.days_total}`),
  },
]
