import { Link } from '@tanstack/react-router'
import { useEffect } from 'react'
import { useSharedRuns } from '../../api/queries/runs'
import type { SharedRun } from '../../api/types/runs'
import { ListView } from '../../components/ListView'
import type { Column } from '../../components/VirtualTable'
import { istDateTime } from '../../format/time'
import styles from '../../styles/runs.module.css'
import { headlineColumns } from '../runs/runColumns'
import { PageHeader } from '../shell/PageHeader'
import { ReadFailure } from '../../components/ReadFailure'

const SEEN = 'ssp-shared-seen'

export function seenShared() {
  try {
    return Number(localStorage.getItem(SEEN) ?? 0)
  } catch {
    return 0
  }
}

function markSeen(ts: number) {
  try {
    localStorage.setItem(SEEN, String(ts))
  } catch {
    return
  }
}

export function newSince(runs: SharedRun[], seen: number) {
  return runs.filter((run) => run.shared_ts > seen)
}

export const SHARED_RUN: Column<SharedRun>[] = [
  {
    key: 'name',
    header: 'Run',
    rem: 17,
    text: 'wrap',
    cell: (run) => (
      <Link to="/runs/$id" params={{ id: run.run_id }}>
        {run.name}
      </Link>
    ),
  },
  { key: 'owner', header: 'Owner', rem: 9, text: 'line', cell: (run) => run.owner.username },
  { key: 'when', header: 'Shared', rem: 10, cell: (run) => istDateTime(run.shared_ts) },
]

const COLUMNS: Column<SharedRun>[] = [
  ...SHARED_RUN,
  { key: 'strategy', header: 'Strategy', rem: 17, text: 'wrap', cell: (run) => run.strategy_name },
  ...headlineColumns<SharedRun>(),
]

export function SharedWithMePage() {
  const shared = useSharedRuns()
  const newest = shared.data?.[0]?.shared_ts
  useEffect(() => {
    if (newest !== undefined) {
      markSeen(Math.max(newest, seenShared()))
    }
  }, [newest])
  return (
    <section className={styles.page} aria-label="Shared">
      <PageHeader title="Shared with me" />
      <p className={styles.note}>Each opens read-only; each figure is the run's base view</p>
      <ReadFailure what="The shared runs" query={shared} />
      <ListView
        keep="list:shared"
        label="Shared with me"
        columns={COLUMNS}
        rows={shared.data ?? []}
        rowKey={(run) => run.run_id}
        searchText={(run) => `${run.name} ${run.owner.username} ${run.strategy_name}`}
        empty={shared.isPending ? 'Reading what is shared…' : 'Nothing is shared with you'}
      />
    </section>
  )
}
