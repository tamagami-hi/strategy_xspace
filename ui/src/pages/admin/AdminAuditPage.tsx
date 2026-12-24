import { type FormEvent } from 'react'
import { auditKey, rowsOf, usePages } from '../../api/queries/admin'
import type { AuditRow } from '../../api/types/admin'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { isUuid, readableDetail } from '../../format/detail'
import { istDateTime } from '../../format/time'
import { kindName } from '../jobs/JobsPage'
import styles from '../../styles/admin.module.css'
import { More } from './More'
import { Panel } from './Panel'
import { ReadFailure } from '../../components/ReadFailure'
import { problemsOf } from './Problems'
import { useKept } from '../shell/kept'

const PAGE_ROWS = '100'

interface Filter {
  action: string
  actor: string
}

const NO_FILTER: Filter = { action: '', actor: '' }

function auditPath({ action, actor }: Filter) {
  const asked = new URLSearchParams({ limit: PAGE_ROWS })
  if (action !== '') {
    asked.set('action', action)
  }
  if (actor !== '') {
    asked.set('actor', actor)
  }
  return `/api/v1/admin/audit?${asked}`
}

const KINDS: Record<string, string> = {
  user: 'user',
  strategy: 'strategy',
  run: 'run',
  sweep: 'sweep',
  job: 'job',
  brokerage_plan: 'brokerage plan',
  setting: 'setting',
  lot_sizes: 'lot sizes',
  store: 'the store',
  mcp_client: 'Claude connection',
  mcp_clients: 'other callers',
  client_id: 'unknown Client ID',
}

export function targetText({ target_kind: kind, target_id: id, target_name: name }: AuditRow) {
  if (kind === null) {
    return ''
  }
  const what = KINDS[kind] ?? kind.replaceAll('_', ' ')
  if (name !== null && name !== undefined) {
    return `${what} ${kind === 'job' ? kindName(name) : name}`
  }
  if (id === null) {
    return what
  }
  return isUuid(id) ? `${what}, since removed` : `${what} ${id}`
}

const COLUMNS: Column<AuditRow>[] = [
  { key: 'at', header: 'When', rem: 10, cell: (row) => istDateTime(row.at_ts) },
  { key: 'actor', header: 'Actor', rem: 8, cell: (row) => row.actor_username ?? '' },
  { key: 'action', header: 'Action', rem: 8.5, cell: (row) => row.action },
  { key: 'target', header: 'Target', rem: 8, text: 'wrap', cell: targetText },
  { key: 'email', header: 'Google email', rem: 10, cell: (row) => row.access_email ?? '' },
  { key: 'address', header: 'Address', rem: 5.5, cell: (row) => row.address ?? '' },
  { key: 'detail', header: 'Detail', rem: 8, text: 'wrap', cell: (row) => readableDetail(row.detail) },
]

export function AdminAuditPage() {
  const [draft, setDraft] = useKept('admin:audit:draft', NO_FILTER)
  const [filter, setFilter] = useKept('admin:audit:filter', NO_FILTER)
  const pages = usePages<AuditRow>([...auditKey, 'log', filter], auditPath(filter))
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setFilter({ action: draft.action.trim(), actor: draft.actor.trim() })
  }
  return (
    <section className={styles.page} aria-label="Audit log">
      <ReadFailure what="The audit log" query={pages} alone={problemsOf} />
      <Panel title="Audit log">
        <form className={styles.tools} onSubmit={submit} aria-label="Filter the log">
          <label>
            Action
            <input value={draft.action} onChange={(event) => setDraft({ ...draft, action: event.target.value })} />
          </label>
          <label>
            Actor
            <input value={draft.actor} onChange={(event) => setDraft({ ...draft, actor: event.target.value })} />
          </label>
          <button type="submit">Filter</button>
        </form>
        <VirtualTable
          label="Audit log"
          columns={COLUMNS}
          rows={rowsOf(pages.data)}
          rowKey={(row) => row.id}
          empty="No event is recorded"
        />
      </Panel>
      <More pages={pages} noun="events" />
    </section>
  )
}
