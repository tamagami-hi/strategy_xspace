import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useRunList } from '../../api/queries/runs'
import type { RunSummary } from '../../api/types/runs'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { counted } from '../../format/counts'
import styles from '../../styles/runs.module.css'
import { RUN_NAME, RUN_STATUS, headlineColumns } from './runColumns'

const PAGE_SIZE = 50
const MOST_COMPARED = 6

function toggled(chosen: string[], id: string) {
  return chosen.includes(id) ? chosen.filter((each) => each !== id) : [...chosen, id]
}

function Paging({ total, page, onPage }: { total: number; page: number; onPage: (page: number) => void }) {
  if (total === 0) {
    return null
  }
  const first = page * PAGE_SIZE + 1
  const last = Math.min(first + PAGE_SIZE - 1, total)
  return (
    <div className={styles.row}>
      <button type="button" disabled={page === 0} onClick={() => onPage(page - 1)}>
        Newer
      </button>
      <span className={styles.note}>
        Runs {first} to {last} of {total}
      </span>
      <button type="button" disabled={last === total} onClick={() => onPage(page + 1)}>
        Older
      </button>
    </div>
  )
}

function CompareLink({ chosen }: { chosen: string[] }) {
  if (chosen.length < 2) {
    return <p className={styles.note}>Choose up to {MOST_COMPARED} finished runs to compare them</p>
  }
  return (
    <Link to="/compare" search={{ runs: chosen.join(',') }}>
      Compare {counted(chosen.length, 'runs')}
    </Link>
  )
}

export function RunListPage() {
  const runs = useRunList()
  const [page, setPage] = useState(0)
  const [chosen, setChosen] = useState<string[]>([])
  const rows = runs.data ?? []
  const columns: Column<RunSummary>[] = [
    {
      key: 'compare',
      header: 'Compare',
      cell: (run) => (
        <input
          type="checkbox"
          aria-label={`Compare ${run.name}`}
          checked={chosen.includes(run.id)}
          disabled={run.status !== 'done' || (chosen.length === MOST_COMPARED && !chosen.includes(run.id))}
          onChange={() => setChosen(toggled(chosen, run.id))}
        />
      ),
    },
    RUN_NAME,
    ...RUN_STATUS,
    ...headlineColumns<RunSummary>(),
    { key: 'strategy', header: 'Strategy', cell: (run) => `${run.strategy.name}, version ${run.strategy.version}` },
    { key: 'range', header: 'Range', cell: (run) => `${run.date_from} to ${run.date_to}` },
  ]
  return (
    <section className={styles.page} aria-label="Runs">
      <h2>Your runs</h2>
      <p className={styles.note}>Newest first; each figure is the run's base view</p>
      {runs.isError && (
        <p role="alert" className={styles.problem}>
          {runs.error.message}
        </p>
      )}
      <CompareLink chosen={chosen} />
      <VirtualTable
        label="Runs"
        columns={columns}
        rows={rows.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE)}
        rowKey={(run) => run.id}
        empty={runs.isPending ? 'Reading the runs…' : 'No run yet'}
      />
      <Paging total={rows.length} page={page} onPage={setPage} />
    </section>
  )
}
