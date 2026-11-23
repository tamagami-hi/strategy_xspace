import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import type { Metrics } from '../../api/types'
import type { RunSummary, SharedRun } from '../../api/types/runs'
import type { Sweep } from '../../api/types/sweeps'
import { Card } from '../../components/Card'
import { counted, partOf } from '../../format/counts'
import styles from '../../styles/home.module.css'
import { objectiveOf } from '../sweeps/objectives'
import { type Figure, NET, figureOf } from './figures'

const RUNS_SHOWN = 4
const SWEEPS_SHOWN = 2
const SHARED_SHOWN = 2
const EMPTY = 'No result yet. A run or a sweep shows here with its net P&L once it is done.'

interface Row {
  key: string
  name: ReactNode
  detail: string
  strategy: string
  net: Figure
}

function versionOf(strategy: { name: string; version: number }) {
  return `${strategy.name}, version ${strategy.version}`
}

function runDetail(run: RunSummary & { metrics: Metrics }) {
  const trades = counted(run.metrics.trades.value, 'trades')
  return run.name.includes(run.date_from) ? trades : `${run.date_from} to ${run.date_to}, ${trades}`
}

function runRow(run: RunSummary & { metrics: Metrics }): Row {
  return {
    key: `run ${run.id}`,
    name: (
      <Link to="/runs/$id" params={{ id: run.id }}>
        {run.name}
      </Link>
    ),
    detail: runDetail(run),
    strategy: versionOf(run.strategy),
    net: figureOf(NET, run.metrics),
  }
}

function bestOf(sweep: Sweep): Figure {
  const metrics = sweep.best_trial?.metrics
  if (!metrics) {
    return { label: NET[1], value: 'none yet', basis: 'no trial has finished', more: [] }
  }
  const net = figureOf(NET, metrics as unknown as Metrics)
  const objective = objectiveOf(sweep.objective)?.label ?? sweep.objective
  return { ...net, basis: `best trial by ${objective}, ${net.basis}` }
}

export function sweepName(sweep: Sweep) {
  return sweep.run_fields?.name || versionOf(sweep.strategy)
}

function sweepRow(sweep: Sweep): Row {
  const range = sweep.run_fields ? `${sweep.run_fields.date_from} to ${sweep.run_fields.date_to}, ` : ''
  return {
    key: `sweep ${sweep.id}`,
    name: (
      <Link to="/sweeps/$id" params={{ id: sweep.id }}>
        {sweepName(sweep)}
      </Link>
    ),
    detail: `${range}${partOf(sweep.trials_done, sweep.trials_total, 'trials')}`,
    strategy: versionOf(sweep.strategy),
    net: bestOf(sweep),
  }
}

function sharedRow(run: SharedRun & { metrics: Metrics }): Row {
  return {
    key: `shared ${run.run_id}`,
    name: (
      <Link to="/runs/$id" params={{ id: run.run_id }}>
        {run.name}
      </Link>
    ),
    detail: `shared by ${run.owner.username}`,
    strategy: run.strategy_name,
    net: figureOf(NET, run.metrics),
  }
}

function hasMetrics<T extends { metrics: Metrics | null }>(row: T): row is T & { metrics: Metrics } {
  return row.metrics !== null
}

export function recentRows(runs: RunSummary[], sweeps: Sweep[], shared: SharedRun[]) {
  return [
    ...runs.filter((run) => run.status === 'done').filter(hasMetrics).slice(0, RUNS_SHOWN).map(runRow),
    ...sweeps.filter((sweep) => sweep.status === 'done').slice(0, SWEEPS_SHOWN).map(sweepRow),
    ...shared.filter(hasMetrics).slice(0, SHARED_SHOWN).map(sharedRow),
  ]
}

export function RecentResults({ rows, children }: { rows: Row[]; children?: ReactNode }) {
  return (
    <Card title="Recent results" actions={<Link to="/runs">All runs</Link>}>
      {children}
      {rows.length === 0 ? (
        <p className={styles.note}>{EMPTY}</p>
      ) : (
        <div className={styles.tableBox}>
          <table className={styles.table} aria-label="Recent results">
            <thead>
              <tr>
                <th scope="col">Result</th>
                <th scope="col" className={styles.wide}>
                  Strategy
                </th>
                <th scope="col" className={styles.end}>
                  Net P&L
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.key}>
                  <td>
                    <span className={styles.rowName}>{row.name}</span>
                    <span className={styles.note}>{row.detail}</span>
                  </td>
                  <td className={`${styles.soft} ${styles.wide}`}>{row.strategy}</td>
                  <td className={styles.end}>
                    <span className={styles.net} data-tone={row.net.tone}>
                      {row.net.value}
                    </span>
                    <span className={styles.note}>{row.net.basis}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Card>
  )
}
