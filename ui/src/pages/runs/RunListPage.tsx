import { Link, useNavigate } from '@tanstack/react-router'
import { ACTIVE, useRunList } from '../../api/queries/runs'
import type { RunSummary } from '../../api/types/runs'
import { type ListFilter, ListView } from '../../components/ListView'
import { Menu } from '../../components/Menu'
import { RemoveButton } from '../../components/RemoveButton'
import type { Column } from '../../components/VirtualTable'
import { MoreIcon } from '../../components/icons'
import { useAskedRow } from '../../components/useAskedRow'
import { counted } from '../../format/counts'
import components from '../../styles/components.module.css'
import styles from '../../styles/runs.module.css'
import { useKept } from '../shell/kept'
import { PageHeader } from '../shell/PageHeader'
import { RemoveRun } from './RemoveRun'
import { RUN_NAME, RUN_STATUS, headlineColumns } from './runColumns'
import { ReadFailure } from '../../components/ReadFailure'

const MOST_COMPARED = 6

const FILTERS: readonly ListFilter<RunSummary>[] = [
  { name: 'Finished', keeps: (run) => run.status === 'done' },
  { name: 'Running or queued', keeps: (run) => ACTIVE.includes(run.status) },
  { name: 'Failed or cancelled', keeps: (run) => run.status === 'failed' || run.status === 'cancelled' },
]

function toggled(chosen: string[], id: string) {
  return chosen.includes(id) ? chosen.filter((each) => each !== id) : [...chosen, id]
}

function CompareLink({ chosen }: { chosen: string[] }) {
  if (chosen.length < 2) {
    return <span className={styles.note}>Tick up to {MOST_COMPARED} finished runs to compare them</span>
  }
  return (
    <Link to="/compare" search={{ runs: chosen.join(',') }} data-variant="primary">
      Compare {counted(chosen.length, 'runs')}
    </Link>
  )
}

function RowActions({ run, onRemove }: { run: RunSummary; onRemove: () => void }) {
  const navigate = useNavigate()
  return (
    <span className={components.rowActions}>
      <RemoveButton row name={run.name} onAsk={onRemove} />
      <Menu
        label={`Actions for ${run.name}`}
        button={<MoreIcon />}
        items={[
          { label: 'Open the result', onSelect: () => void navigate({ to: '/runs/$id', params: { id: run.id } }) },
          {
            label: 'Set up another run of this version',
            onSelect: () =>
              void navigate({ to: '/runs/new', search: { strategy: run.strategy.id, version: run.strategy.version } }),
          },
          {
            label: 'Open the strategy',
            onSelect: () => void navigate({ to: '/strategies/$id', params: { id: run.strategy.id } }),
          },
        ]}
      />
    </span>
  )
}

export function RunListPage() {
  const runs = useRunList()
  const [ticked, setTicked] = useKept<string[]>('list:runs:compare', [])
  const rows = runs.data ?? []
  const removing = useAskedRow(rows, () => runs.refetch())
  const chosen = runs.data ? ticked.filter((id) => rows.some((run) => run.id === id && run.status === 'done')) : ticked
  function removed() {
    setTicked(chosen.filter((id) => id !== removing.asked?.id))
    removing.done()
  }
  const columns: Column<RunSummary>[] = [
    {
      key: 'compare',
      header: 'Compare',
      rem: 5,
      cell: (run) => (
        <input
          type="checkbox"
          aria-label={`Compare ${run.name}`}
          checked={chosen.includes(run.id)}
          disabled={run.status !== 'done' || (chosen.length === MOST_COMPARED && !chosen.includes(run.id))}
          onChange={() => setTicked(toggled(chosen, run.id))}
        />
      ),
    },
    RUN_NAME,
    ...RUN_STATUS,
    ...headlineColumns<RunSummary>(),
    { key: 'strategy', header: 'Strategy', rem: 17, text: 'wrap', cell: (run) => `${run.strategy.name}, version ${run.strategy.version}` },
    { key: 'range', header: 'Range', rem: 14, text: 'line', cell: (run) => `${run.date_from} to ${run.date_to}` },
    { key: 'actions', header: '', rem: 10, end: true, cell: (run) => <RowActions run={run} onRemove={() => removing.ask(run)} /> },
  ]
  return (
    <section className={styles.page} aria-label="Runs">
      <PageHeader
        title="Runs"
        meta={<span>Newest first; each figure is the run's base view</span>}
        actions={<CompareLink chosen={chosen} />}
      />
      <ReadFailure what="The runs" query={runs} />
      <ListView
        keep="list:runs"
        label="Runs"
        columns={columns}
        rows={rows}
        rowKey={(run) => run.id}
        searchText={(run) => `${run.name} ${run.strategy.name}`}
        filters={FILTERS}
        empty={runs.isPending ? 'Reading the runs…' : 'No run yet'}
      />
      {removing.asked && <RemoveRun run={removing.asked} onClose={removing.done} onRemoved={removed} />}
    </section>
  )
}
