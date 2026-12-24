import { Link, useNavigate } from '@tanstack/react-router'
import { ACTIVE } from '../../api/queries/runs'
import { useSweepList } from '../../api/queries/sweeps'
import type { Sweep } from '../../api/types/sweeps'
import { type ListFilter, ListView } from '../../components/ListView'
import { Menu } from '../../components/Menu'
import { RemoveButton } from '../../components/RemoveButton'
import type { Column } from '../../components/VirtualTable'
import { MoreIcon } from '../../components/icons'
import { useAskedRow } from '../../components/useAskedRow'
import { partOf } from '../../format/counts'
import { valueText } from '../../results/Tiles'
import { leftOutLabel } from '../../results/leftOutLabel'
import components from '../../styles/components.module.css'
import styles from '../../styles/runs.module.css'
import { PageHeader } from '../shell/PageHeader'
import { objectiveOf } from './objectives'
import { RemoveSweep } from './RemoveSweep'
import { sweepName } from './sweepName'
import { ReadFailure } from '../../components/ReadFailure'

const KINDS: Record<string, string> = { grid: 'Grid', random: 'Random', walk_forward: 'Walk-forward' }

const FILTERS: readonly ListFilter<Sweep>[] = [
  { name: 'Finished', keeps: (sweep) => sweep.status === 'done' },
  { name: 'Running or queued', keeps: (sweep) => ACTIVE.includes(sweep.status) },
  { name: 'Walk-forward', keeps: (sweep) => sweep.kind === 'walk_forward' },
]

function bestText(sweep: Sweep) {
  const metric = sweep.best_trial?.metrics?.[sweep.objective]
  if (!metric) {
    return 'none yet'
  }
  const leftOut = leftOutLabel(sweep.best_trial?.metrics)
  return (
    <>
      {valueText(metric)}
      {leftOut && <span className={styles.basis}> {leftOut}</span>}
    </>
  )
}

function RowActions({ sweep, onRemove }: { sweep: Sweep; onRemove: () => void }) {
  const navigate = useNavigate()
  return (
    <span className={components.rowActions}>
      <RemoveButton row name={sweepName(sweep)} onAsk={onRemove} />
      <Menu
        label={`Actions for ${sweepName(sweep)}`}
        button={<MoreIcon />}
        items={[
          { label: 'Open the sweep', onSelect: () => void navigate({ to: '/sweeps/$id', params: { id: sweep.id } }) },
          {
            label: 'Set up another sweep of this version',
            onSelect: () =>
              void navigate({ to: '/sweeps/new', search: { strategy: sweep.strategy.id, version: sweep.strategy.version } }),
          },
        ]}
      />
    </span>
  )
}

const COLUMNS: Column<Sweep>[] = [
  {
    key: 'name',
    header: 'Sweep',
    rem: 17,
    text: 'wrap',
    cell: (sweep) => (
      <Link to="/sweeps/$id" params={{ id: sweep.id }}>
        {sweepName(sweep)}
      </Link>
    ),
  },
  { key: 'kind', header: 'Kind', rem: 8, text: 'line', cell: (sweep) => KINDS[sweep.kind] ?? sweep.kind },
  { key: 'status', header: 'Status', rem: 6.5, text: 'line', cell: (sweep) => sweep.status },
  { key: 'trials', header: 'Trials', rem: 10.5, cell: (sweep) => partOf(sweep.trials_done, sweep.trials_total, 'trials') },
  { key: 'objective', header: 'Objective', rem: 9.5, text: 'line', cell: (sweep) => objectiveOf(sweep.objective)?.label ?? sweep.objective },
  { key: 'best', header: 'Best trial', rem: 9, text: 'wrap', cell: bestText },
  { key: 'strategy', header: 'Strategy', rem: 17, text: 'wrap', cell: (sweep) => `${sweep.strategy.name}, version ${sweep.strategy.version}` },
  {
    key: 'range',
    header: 'Range',
    rem: 14,
    text: 'line',
    cell: (sweep) => (sweep.run_fields ? `${sweep.run_fields.date_from} to ${sweep.run_fields.date_to}` : ''),
  },
]

export function SweepListPage() {
  const sweeps = useSweepList()
  const removing = useAskedRow(sweeps.data ?? [], () => sweeps.refetch())
  const columns: Column<Sweep>[] = [
    ...COLUMNS,
    { key: 'actions', header: '', rem: 10, end: true, cell: (sweep) => <RowActions sweep={sweep} onRemove={() => removing.ask(sweep)} /> },
  ]
  return (
    <section className={styles.page} aria-label="Sweeps">
      <PageHeader title="Sweeps" meta={<span>Newest first; the best trial by each sweep's objective</span>} />
      <ReadFailure what="The sweeps" query={sweeps} />
      <ListView
        keep="list:sweeps"
        label="Sweeps"
        columns={columns}
        rows={sweeps.data ?? []}
        rowKey={(sweep) => sweep.id}
        searchText={(sweep) => `${sweepName(sweep)} ${sweep.strategy.name}`}
        filters={FILTERS}
        empty={sweeps.isPending ? 'Reading the sweeps…' : 'No sweep yet: set one up from a strategy'}
      />
      {removing.asked && <RemoveSweep sweep={removing.asked} onClose={removing.done} onRemoved={removing.done} />}
    </section>
  )
}
