import { Link, useNavigate } from '@tanstack/react-router'
import { ACTIVE } from '../../api/queries/runs'
import { useSweepList } from '../../api/queries/sweeps'
import type { Sweep } from '../../api/types/sweeps'
import { type ListFilter, ListView } from '../../components/ListView'
import { Menu } from '../../components/Menu'
import type { Column } from '../../components/VirtualTable'
import { MoreIcon } from '../../components/icons'
import { partOf } from '../../format/counts'
import { valueText } from '../../results/Tiles'
import styles from '../../styles/runs.module.css'
import { PageHeader } from '../shell/PageHeader'
import { objectiveOf } from './objectives'

const KINDS: Record<string, string> = { grid: 'Grid', random: 'Random', walk_forward: 'Walk-forward' }

const FILTERS: readonly ListFilter<Sweep>[] = [
  { name: 'Finished', keeps: (sweep) => sweep.status === 'done' },
  { name: 'Running or queued', keeps: (sweep) => ACTIVE.includes(sweep.status) },
  { name: 'Walk-forward', keeps: (sweep) => sweep.kind === 'walk_forward' },
]

function nameOf(sweep: Sweep) {
  return sweep.run_fields?.name || `${sweep.strategy.name}, version ${sweep.strategy.version}`
}

function bestText(sweep: Sweep) {
  const metric = sweep.best_trial?.metrics?.[sweep.objective]
  return metric ? valueText(metric) : 'none yet'
}

function RowActions({ sweep }: { sweep: Sweep }) {
  const navigate = useNavigate()
  return (
    <Menu
      label={`Actions for ${nameOf(sweep)}`}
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
  )
}

const COLUMNS: Column<Sweep>[] = [
  {
    key: 'name',
    header: 'Sweep',
    cell: (sweep) => (
      <Link to="/sweeps/$id" params={{ id: sweep.id }}>
        {nameOf(sweep)}
      </Link>
    ),
  },
  { key: 'kind', header: 'Kind', cell: (sweep) => KINDS[sweep.kind] ?? sweep.kind },
  { key: 'status', header: 'Status', cell: (sweep) => sweep.status },
  { key: 'trials', header: 'Trials', cell: (sweep) => partOf(sweep.trials_done, sweep.trials_total, 'trials') },
  { key: 'objective', header: 'Objective', cell: (sweep) => objectiveOf(sweep.objective)?.label ?? sweep.objective },
  { key: 'best', header: 'Best trial', cell: bestText },
  { key: 'strategy', header: 'Strategy', cell: (sweep) => `${sweep.strategy.name}, version ${sweep.strategy.version}` },
  {
    key: 'range',
    header: 'Range',
    cell: (sweep) => (sweep.run_fields ? `${sweep.run_fields.date_from} to ${sweep.run_fields.date_to}` : ''),
  },
  { key: 'actions', header: '', cell: (sweep) => <RowActions sweep={sweep} /> },
]

export function SweepListPage() {
  const sweeps = useSweepList()
  return (
    <section className={styles.page} aria-label="Sweeps">
      <PageHeader title="Sweeps" meta={<span>Newest first; the best trial by each sweep's objective</span>} />
      {sweeps.isError && (
        <p role="alert" className={styles.problem}>
          {sweeps.error.message}
        </p>
      )}
      <ListView
        label="Sweeps"
        columns={COLUMNS}
        rows={sweeps.data ?? []}
        rowKey={(sweep) => sweep.id}
        searchText={(sweep) => `${nameOf(sweep)} ${sweep.strategy.name}`}
        filters={FILTERS}
        empty={sweeps.isPending ? 'Reading the sweeps…' : 'No sweep yet: set one up from a strategy'}
      />
    </section>
  )
}
