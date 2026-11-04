import { Link } from '@tanstack/react-router'
import type { Trial } from '../../api/types/sweeps'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import styles from '../../styles/runs.module.css'
import { MetricCell } from '../runs/runColumns'
import { objectiveOf } from './objectives'
import { parametersText } from './trialText'

export interface WindowRow {
  window: number
  inSample?: Trial
  outOfSample?: Trial
}

function sameParameters(left: Trial, right: Trial) {
  return parametersText(left.parameters) === parametersText(right.parameters)
}

export function windowsOf(trials: Trial[]): WindowRow[] {
  const windows = [...new Set(trials.flatMap((each) => (each.window === null ? [] : [each.window])))].toSorted((a, b) => a - b)
  return windows.map((window) => {
    const held = trials.filter((each) => each.window === window)
    const outOfSample = held.find((each) => each.is_oos === true)
    const inSample = outOfSample && held.find((each) => each.is_oos !== true && sameParameters(each, outOfSample))
    return { window, inSample, outOfSample }
  })
}

function TrialResult({ trial, objective, basis, name }: { trial?: Trial; objective: string; basis: string; name: string }) {
  if (trial === undefined) {
    return null
  }
  return (
    <>
      <MetricCell metric={trial.metrics?.[objective]} basis={basis} />{' '}
      <Link to="/runs/$id" params={{ id: trial.run_id }}>
        {name}
      </Link>
    </>
  )
}

export function WindowsSection({ trials, objective }: { trials: Trial[]; objective: string }) {
  const basis = objectiveOf(objective)?.basis ?? ''
  const columns: Column<WindowRow>[] = [
    { key: 'window', header: 'Window', cell: (row) => row.window },
    {
      key: 'parameters',
      header: 'Parameters chosen',
      cell: (row) => (row.outOfSample ? parametersText(row.outOfSample.parameters) : ''),
    },
    {
      key: 'in',
      header: 'In-sample best',
      cell: (row) => <TrialResult trial={row.inSample} objective={objective} basis={basis} name="Open in sample" />,
    },
    {
      key: 'out',
      header: 'Out of sample',
      cell: (row) => <TrialResult trial={row.outOfSample} objective={objective} basis={basis} name="Open out of sample" />,
    },
  ]
  return (
    <section className={styles.group} aria-label="The walk-forward windows">
      <h3>The walk-forward windows</h3>
      <VirtualTable
        label="Walk-forward windows"
        columns={columns}
        rows={windowsOf(trials)}
        rowKey={(row) => row.window}
        empty="No window is finished yet"
      />
    </section>
  )
}
