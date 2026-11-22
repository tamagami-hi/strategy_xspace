import { useState } from 'react'
import { type EventFilters, useEventPages } from '../api/queries/results'
import type { EventRow } from '../api/types'
import { InstrumentName } from '../chain/InstrumentName'
import { type Column, VirtualTable } from '../components/VirtualTable'
import { partOf } from '../format/counts'
import { readableDetail } from '../format/detail'
import { istSeconds } from '../format/time'
import { ReadFailure } from '../components/ReadFailure'
import { problemsOf } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'

const KINDS = [
  ['condition_true', 'A condition held'],
  ['entry_missed', 'Entry missed'],
  ['entry_unfilled', 'Entry not filled'],
  ['expiry_session_missing', 'Expiry session missing'],
  ['filled_at_decision_touch', "Filled at the decision's touch"],
  ['filter_not_applied', 'Filter not applied'],
  ['gap', 'Gap in the data'],
  ['holding_gap', 'Gap while holding'],
  ['holding_mark', 'Position marked overnight'],
  ['holding_unclosed', 'Position left open'],
  ['order', 'Order'],
  ['order_lapsed', 'Order lapsed'],
  ['order_refused', 'Order refused'],
  ['re_entry_armed', 'Re-entry armed'],
  ['settlement', 'Expiry settlement'],
  ['skip_filter', 'Day skipped by a filter'],
  ['unfilled_at_close', 'Not filled by the close'],
  ['warning', 'Warning'],
] as const


const COLUMNS: Column<EventRow>[] = [
  { key: 'date', header: 'Date', cell: (event) => event.date },
  { key: 'time', header: 'Time', cell: (event) => istSeconds(event.ts) },
  { key: 'kind', header: 'Kind', cell: (event) => event.kind },
  { key: 'leg', header: 'Leg', cell: (event) => (event.leg === null ? '' : event.leg + 1) },
  { key: 'instrument', header: 'Instrument', cell: (event) => <InstrumentName id={event.security_id} /> },
  { key: 'detail', header: 'Detail', cell: (event) => readableDetail(event.detail) },
]

export function EventsTab({ run }: { run: string }) {
  const [filters, setFilters] = useState<EventFilters>({ date: '', kind: '' })
  const pages = useEventPages(run, filters)
  const fetched = pages.data?.pages ?? []
  const rows = fetched.flatMap((page) => page.items)
  const total = fetched.at(0)?.total ?? rows.length
  return (
    <section aria-label="Events" className={styles.section}>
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
          <select
            value={filters.kind}
            onChange={(event) => setFilters((current) => ({ ...current, kind: event.target.value }))}
          >
            <option value="">Every kind</option>
            {KINDS.map(([kind, name]) => (
              <option key={kind} value={kind}>
                {name}
              </option>
            ))}
          </select>
        </label>
      </div>
      <ReadFailure what="The events" query={pages} alone={problemsOf} />
      <VirtualTable
        label="Events"
        columns={COLUMNS}
        rows={rows}
        rowKey={(event) => `${event.ts}-${event.kind}-${event.leg}-${event.security_id}`}
        empty={pages.isPending ? 'Reading the events…' : 'No events match'}
      />
      <div className={styles.paging}>
        <span className={styles.note}>Showing {partOf(rows.length, total, 'events')}</span>
        {pages.hasNextPage && (
          <button type="button" disabled={pages.isFetchingNextPage} onClick={() => void pages.fetchNextPage()}>
            More events
          </button>
        )}
      </div>
    </section>
  )
}
