import { isGone } from '../api/gone'
import { type EventFilters, useEventPages } from '../api/queries/results'
import type { EventRow } from '../api/types'
import { InstrumentName } from '../chain/InstrumentName'
import { type Column, VirtualTable } from '../components/VirtualTable'
import { partOf } from '../format/counts'
import { readableDetail } from '../format/detail'
import { EVENTS, eventName } from '../format/events'
import { istSeconds } from '../format/time'
import { ReadFailure } from '../components/ReadFailure'
import { problemsOf } from '../pages/admin/Problems'
import styles from '../styles/results.module.css'
import { useKept } from '../pages/shell/kept'
import { TRIAL_NO_EVENTS } from './trialNotes'

const COLUMNS: Column<EventRow>[] = [
  { key: 'date', header: 'Date', rem: 7, cell: (event) => event.date },
  { key: 'time', header: 'Time', rem: 6, cell: (event) => istSeconds(event.ts) },
  { key: 'kind', header: 'Kind', rem: 13, text: 'line', cell: (event) => eventName(event.kind) },
  { key: 'leg', header: 'Leg', rem: 4, cell: (event) => (event.leg === null ? '' : event.leg + 1) },
  { key: 'instrument', header: 'Instrument', rem: 15, text: 'line', cell: (event) => <InstrumentName instrumentKey={event.key} /> },
  { key: 'detail', header: 'Detail', rem: 13, text: 'wrap', cell: (event) => readableDetail(event.detail) },
]

export function EventsTab({ run, trial }: { run: string; trial: boolean }) {
  const [filters, setFilters] = useKept<EventFilters>(`run:${run}:events:filters`, { date: '', kind: '' })
  const pages = useEventPages(run, filters)
  if (trial && isGone(pages.error)) {
    return (
      <section aria-label="Events" className={styles.section}>
        <p className={styles.note}>{TRIAL_NO_EVENTS}</p>
      </section>
    )
  }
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
            {EVENTS.map(([kind, name]) => (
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
        rowKey={(event) => `${event.ts}-${event.kind}-${event.leg}-${event.key}`}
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
