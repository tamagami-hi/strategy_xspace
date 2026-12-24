import { Link } from '@tanstack/react-router'
import type { Sweep, Trial } from '../../api/types/sweeps'
import { Card } from '../../components/Card'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { leftOutLabel } from '../../results/leftOutLabel'
import { MetricCell } from '../runs/runColumns'
import { objectiveOf } from './objectives'
import { DROPPED_HEADER, PURGE_HEADER, embargoText, purgedText } from './purgeText'
import { LEFT_OUT_HEADER } from './TrialTable'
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

function leftOutOf({ inSample, outOfSample }: WindowRow) {
  const sides = [
    ['In sample', leftOutLabel(inSample?.metrics)],
    ['Out of sample', leftOutLabel(outOfSample?.metrics)],
  ]
  return sides.flatMap(([side, said]) => (said === undefined ? [] : [`${side}: ${said}`])).join('. ')
}

export function WindowsSection({ trials, sweep }: { trials: Trial[]; sweep: Sweep }) {
  const windows = windowsOf(trials)
  const leftOut: Column<WindowRow> = { key: 'left_out', header: LEFT_OUT_HEADER, rem: 17, text: 'wrap', cell: leftOutOf }
  const { objective } = sweep
  const basis = objectiveOf(objective)?.basis ?? ''
  const columns: Column<WindowRow>[] = [
    { key: 'window', header: 'Window', rem: 5, cell: (row) => row.window },
    {
      key: 'parameters',
      header: 'Parameters chosen',
      rem: 14,
      text: 'wrap',
      cell: (row) => (row.outOfSample ? parametersText(row.outOfSample.parameters) : ''),
    },
    {
      key: 'in',
      header: 'In-sample best',
      rem: 18,
      text: 'line',
      cell: (row) => <TrialResult trial={row.inSample} objective={objective} basis={basis} name="Open in sample" />,
    },
    { key: 'purged', header: PURGE_HEADER, rem: 9.5, text: 'line', cell: (row) => purgedText(row.inSample) },
    {
      key: 'out',
      header: 'Out of sample',
      rem: 19.5,
      text: 'line',
      cell: (row) => <TrialResult trial={row.outOfSample} objective={objective} basis={basis} name="Open out of sample" />,
    },
    { key: 'dropped', header: DROPPED_HEADER, rem: 12, text: 'line', cell: (row) => purgedText(row.outOfSample) },
    ...(windows.some((row) => leftOutOf(row) !== '') ? [leftOut] : []),
  ]
  return (
    <Card title="The walk-forward windows" description={embargoText(sweep.split)}>
      <VirtualTable
        label="Walk-forward windows"
        columns={columns}
        rows={windows}
        rowKey={(row) => row.window}
        empty="No window is finished yet"
      />
    </Card>
  )
}
