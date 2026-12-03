import { Link } from '@tanstack/react-router'
import type { RunSummary } from '../../api/types/runs'
import type { Sweep } from '../../api/types/sweeps'
import { Card } from '../../components/Card'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import styles from '../../styles/strategies.module.css'
import { RUN_NAME, RUN_STATUS, headlineColumns } from '../runs/runColumns'
import { useStrategyRuns, useStrategySweeps } from './useStrategyWork'
import { ReadFailure } from '../../components/ReadFailure'

const RUN_COLUMNS: Column<RunSummary>[] = [
  RUN_NAME,
  { key: 'version', header: 'Version', rem: 5, cell: (run) => run.strategy.version },
  { key: 'range', header: 'Range', rem: 14, text: 'line', cell: (run) => `${run.date_from} to ${run.date_to}` },
  ...RUN_STATUS,
  ...headlineColumns<RunSummary>(),
]

const SWEEP_KINDS: Record<Sweep['kind'], string> = { grid: 'Grid sweep', random: 'Random sweep', walk_forward: 'Walk-forward' }

const SWEEP_COLUMNS: Column<Sweep>[] = [
  {
    key: 'sweep',
    header: 'Sweep',
    rem: 14,
    cell: (sweep) => (
      <Link to="/sweeps/$id" params={{ id: sweep.id }}>
        {SWEEP_KINDS[sweep.kind]}, version {sweep.strategy.version}
      </Link>
    ),
  },
  { key: 'status', header: 'Status', rem: 6.5, text: 'line', cell: (sweep) => sweep.status },
  { key: 'trials', header: 'Trials done', rem: 7, cell: (sweep) => `${sweep.trials_done} of ${sweep.trials_total}` },
  { key: 'objective', header: 'Objective', rem: 9, text: 'line', cell: (sweep) => sweep.objective },
]

function Runs({ id }: { id: string }) {
  const runs = useStrategyRuns(id)
  if (runs.data === undefined) {
    return runs.isError ? (
      <ReadFailure what="The runs of this strategy" query={runs} />
    ) : (
      <p className={styles.note}>Reading the runs…</p>
    )
  }
  return (
    <>
      <ReadFailure what="The runs of this strategy" query={runs} />
      <VirtualTable label="Runs of this strategy" columns={RUN_COLUMNS} rows={runs.data} rowKey={(run) => run.id} empty="No run of this strategy yet" />
    </>
  )
}

function Sweeps({ id }: { id: string }) {
  const sweeps = useStrategySweeps(id)
  if (sweeps.data === undefined) {
    return sweeps.isError ? (
      <ReadFailure what="The sweeps of this strategy" query={sweeps} />
    ) : (
      <p className={styles.note}>Reading the sweeps…</p>
    )
  }
  return (
    <>
      <ReadFailure what="The sweeps of this strategy" query={sweeps} />
      <VirtualTable
        label="Sweeps of this strategy"
        columns={SWEEP_COLUMNS}
        rows={sweeps.data}
        rowKey={(sweep) => sweep.id}
        empty="No sweep of this strategy yet"
      />
    </>
  )
}

export function StrategyWork({ id }: { id: string }) {
  return (
    <div className={styles.work}>
      <Card title="Runs">
        <Runs id={id} />
      </Card>
      <Card title="Sweeps">
        <Sweeps id={id} />
      </Card>
    </div>
  )
}
