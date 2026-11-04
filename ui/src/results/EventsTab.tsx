import { useState } from 'react'
import { type EventFilters, useEventPages } from '../api/queries/results'
import type { EventRow } from '../api/types'
import { type Column, VirtualTable } from '../components/VirtualTable'
import { partOf } from '../format/counts'
import { istSeconds } from '../format/time'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'

const KINDS = [
  'condition_true',
  'entry_missed',
  'entry_unfilled',
  'expiry_session_missing',
  'filled_at_decision_touch',
  'filter_not_applied',
  'gap',
  'holding_gap',
  'holding_mark',
  'holding_unclosed',
  'order',
  'order_lapsed',
  'order_refused',
  're_entry_armed',
  'settlement',
  'skip_filter',
  'unfilled_at_close',
  'warning',
]

function detailText(detail: unknown) {
  return typeof detail === 'string' ? detail : JSON.stringify(detail)
}

const COLUMNS: Column<EventRow>[] = [
  { key: 'date', header: 'Date', cell: (event) => event.date },
  { key: 'time', header: 'Time', cell: (event) => istSeconds(event.ts) },
  { key: 'kind', header: 'Kind', cell: (event) => event.kind },
  { key: 'leg', header: 'Leg', cell: (event) => (event.leg === null ? '' : event.leg + 1) },
  { key: 'security', header: 'Security', cell: (event) => event.security_id },
  { key: 'detail', header: 'Detail', cell: (event) => detailText(event.detail) },
]

export function EventsTab({ run }: { run: string }) {
  const [filters, setFilters] = useState<EventFilters>({ date: '', kind: '' })
  const pages = useEventPages(run, filters)
  const fetched = pages.data?.pages ?? []
  const rows = fetched.flatMap((page) => page.items)
  const total = fetched.at(0)?.total ?? rows.length
  return (
    <section aria-label="Events" className={styles.trades}>
      <h3>Events</h3>
      <p className={styles.note}>The decision log is the run as executed, whichever view is shown.</p>
      <div className={styles.controls}>
        <label>
          Day
          <input
            type="date"
            value={filters.date}
            onChange={(event) => setFilters((current) => ({ ...current, date: event.target.value }))}
          />
        </label>
        <label>
          Kind
          <input
            list="event-kinds"
            value={filters.kind}
            onChange={(event) => setFilters((current) => ({ ...current, kind: event.target.value.trim() }))}
          />
        </label>
        <datalist id="event-kinds">
          {KINDS.map((kind) => (
            <option key={kind} value={kind} />
          ))}
        </datalist>
      </div>
      <Problems error={pages.error} />
      <VirtualTable
        label="Events"
        columns={COLUMNS}
        rows={rows}
        rowKey={(event) => `${event.ts}-${event.kind}-${event.leg}-${event.security_id}`}
        empty={pages.isPending ? 'Reading the events…' : 'No events match'}
      />
      <div className={styles.paging}>
        <span className={styles.note}>
          Showing {partOf(rows.length, total, 'events')}
        </span>
        {pages.hasNextPage && (
          <button type="button" disabled={pages.isFetchingNextPage} onClick={() => void pages.fetchNextPage()}>
            More events
          </button>
        )}
      </div>
    </section>
  )
}
