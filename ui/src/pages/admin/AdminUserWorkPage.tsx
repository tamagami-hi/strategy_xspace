import { Link, useParams } from '@tanstack/react-router'
import { rowsOf, useAccounts, usePages } from '../../api/queries/admin'
import type { WorkRun, WorkStrategy } from '../../api/types/admin'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { partOf } from '../../format/counts'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { PageHeader } from '../shell/PageHeader'
import { More } from './More'
import { Panel } from './Panel'
import { Problems, problemsOf } from './Problems'
import { ReadFailure } from '../../components/ReadFailure'

function strategyNote(row: WorkStrategy) {
  const copy = row.copied_from && `a copy from ${row.copied_from.owner_username ?? 'a user since removed'}`
  return [row.archived && 'archived', copy].filter(Boolean).join(', ')
}

function daysDone(row: WorkRun) {
  return row.days_total === null ? '' : partOf(row.days_done ?? 0, row.days_total, 'days')
}

const STRATEGY_COLUMNS: Column<WorkStrategy>[] = [
  {
    key: 'name',
    header: 'Name',
    rem: 20,
    text: 'wrap',
    cell: (row) => (
      <Link to="/strategies/$id" params={{ id: row.id }}>
        {row.name}
      </Link>
    ),
  },
  { key: 'version', header: 'Latest version', rem: 7, cell: (row) => row.latest_version },
  { key: 'runs', header: 'Runs', rem: 5, cell: (row) => row.runs },
  { key: 'updated', header: 'Updated', rem: 10, cell: (row) => istDateTime(row.updated_ts) },
  { key: 'note', header: 'Note', rem: 16, text: 'wrap', cell: strategyNote },
]

const RUN_COLUMNS: Column<WorkRun>[] = [
  {
    key: 'name',
    header: 'Name',
    rem: 17,
    text: 'wrap',
    cell: (row) => (
      <Link to="/runs/$id" params={{ id: row.id }}>
        {row.name}
      </Link>
    ),
  },
  { key: 'strategy', header: 'Strategy', rem: 17, text: 'wrap', cell: (row) => `${row.strategy.name}, version ${row.strategy.version}` },
  { key: 'range', header: 'Range', rem: 14, cell: (row) => `${row.date_from} to ${row.date_to}` },
  { key: 'status', header: 'Status', rem: 6.5, cell: (row) => row.status },
  { key: 'days', header: 'Days', rem: 9, cell: daysDone },
]

function Work({ id }: { id: string }) {
  const strategies = usePages<WorkStrategy>(
    ['admin', 'work', id, 'strategies'],
    `/api/v1/strategies?owner_id=${id}&archived=true&limit=100`,
  )
  const runs = usePages<WorkRun>(['admin', 'work', id, 'runs'], `/api/v1/runs?owner_id=${id}&limit=100`)
  return (
    <>
      <Problems error={strategies.error ?? runs.error} />
      <Panel title="Strategies" level={3}>
        <VirtualTable
          label="Strategies"
          columns={STRATEGY_COLUMNS}
          rows={rowsOf(strategies.data)}
          rowKey={(row) => row.id}
          empty="No strategy is saved"
        />
      </Panel>
      <More pages={strategies} noun="strategies" />
      <Panel title="Runs" level={3}>
        <VirtualTable
          label="Runs"
          columns={RUN_COLUMNS}
          rows={rowsOf(runs.data)}
          rowKey={(row) => row.id}
          empty="No run is started"
        />
      </Panel>
      <More pages={runs} noun="runs" />
    </>
  )
}

export function AdminUserWorkPage() {
  const { id } = useParams({ from: '/signed/admin/admin/users/$id' })
  const accounts = useAccounts()
  const account = accounts.data?.items.find((each) => each.id === id)
  if (accounts.data !== undefined && !account) {
    return <p className={styles.note}>No such user</p>
  }
  return (
    <section className={styles.page} aria-label="A user's work">
      <PageHeader title="People" meta={<Link to="/admin/users">All users</Link>} />
      <ReadFailure what="The users" query={accounts} alone={problemsOf} />
      {account && <h2>The work of {account.username}</h2>}
      <p className={styles.lead}>
        Everything here opens read-only: the server refuses any change to another user's work. Each opening is recorded
        in the audit log.
      </p>
      {account && <Work id={id} />}
    </section>
  )
}
