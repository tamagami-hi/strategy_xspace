import { Link } from '@tanstack/react-router'
import { useSharedRuns } from '../../api/queries/runs'
import type { SharedRun } from '../../api/types/runs'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { istDateTime } from '../../format/time'
import styles from '../../styles/runs.module.css'
import { headlineColumns } from '../runs/runColumns'

export const SHARED_RUN: Column<SharedRun>[] = [
  {
    key: 'name',
    header: 'Run',
    cell: (run) => (
      <Link to="/runs/$id" params={{ id: run.run_id }}>
        {run.name}
      </Link>
    ),
  },
  { key: 'owner', header: 'Owner', cell: (run) => run.owner.username },
  { key: 'when', header: 'Shared', cell: (run) => istDateTime(run.shared_ts) },
]

const COLUMNS: Column<SharedRun>[] = [
  ...SHARED_RUN,
  { key: 'strategy', header: 'Strategy', cell: (run) => run.strategy_name },
  ...headlineColumns<SharedRun>(),
]

export function SharedWithMePage() {
  const shared = useSharedRuns()
  return (
    <section className={styles.page} aria-label="Shared">
      <h2>Shared with me</h2>
      <p className={styles.note}>Each opens read-only; each figure is the run's base view</p>
      {shared.isError && (
        <p role="alert" className={styles.problem}>
          {shared.error.message}
        </p>
      )}
      <VirtualTable
        label="Shared with me"
        columns={COLUMNS}
        rows={shared.data ?? []}
        rowKey={(run) => run.run_id}
        empty={shared.isPending ? 'Reading what is shared…' : 'Nothing is shared with you'}
      />
    </section>
  )
}
