import { type FormEvent } from 'react'
import { eventsKey, rowsOf, usePages, useSend } from '../../api/queries/admin'
import type { EventRow, NewEvent } from '../../api/types/admin'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { More } from './More'
import { EventSpans } from './EventSpans'
import { Fields, Panel, Submit } from './Panel'
import { Problems } from './Problems'
import { useKept } from '../shell/kept'

const EVENTS = '/api/v1/admin/market-events'
const KINDS = ['budget', 'policy', 'election', 'results', 'other']
const EVERY = 'every underlying'
const BLANK = { date: '', kind: KINDS[0], description: '', source: '', underlying: '' }

function entered(draft: typeof BLANK): NewEvent {
  const underlying = draft.underlying.trim()
  const input = { date: draft.date, kind: draft.kind, description: draft.description.trim(), source: draft.source.trim() }
  return underlying === '' ? input : { ...input, underlying }
}

export function AdminEventsPage() {
  const pages = usePages<EventRow>(eventsKey, `${EVENTS}?limit=100`)
  const { ask, question } = useConfirm()
  const add = useSend<NewEvent, EventRow>('POST', () => EVENTS, (input) => input, [eventsKey])
  const remove = useSend<EventRow, undefined>('DELETE', (row) => `${EVENTS}/${row.id}`, () => undefined, [eventsKey])
  const [draft, setDraft] = useKept('admin:events:draft', BLANK)
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const input = entered(draft)
    const named = input.underlying === undefined ? '' : ` for ${input.underlying}`
    ask(`Enter the ${input.kind} event on ${input.date}${named}, ${input.description}.`, () =>
      add.mutate(input, { onSuccess: () => setDraft(BLANK) }),
    )
  }
  const columns: Column<EventRow>[] = [
    { key: 'date', header: 'Date', rem: 7.5, cell: (row) => row.date },
    { key: 'kind', header: 'Kind', rem: 7, cell: (row) => row.kind },
    { key: 'description', header: 'Description', rem: 18, text: 'wrap', cell: (row) => row.description },
    { key: 'underlying', header: 'Underlying', rem: 9, cell: (row) => row.underlying ?? EVERY },
    { key: 'source', header: 'Source', rem: 10, text: 'wrap', cell: (row) => row.source },
    { key: 'by', header: 'Entered by', rem: 8, cell: (row) => row.entered_by.username },
    {
      key: 'remove',
      header: '',
      rem: 6,
      cell: (row) => (
        <button
          type="button"
          aria-label={`Remove ${row.description}`}
          onClick={() => ask(`Remove the ${row.kind} event on ${row.date}, ${row.description}.`, () => remove.mutate(row))}
        >
          Remove
        </button>
      ),
    },
  ]
  return (
    <section className={styles.page} aria-label="Market events">
      <p className={styles.lead}>The calendar the analytics break results down by.</p>
      <EventSpans />
      <form className={styles.form} onSubmit={submit} aria-label="Enter an event">
        <h2>Enter an event</h2>
        <Fields>
          <label>
            Date
            <input
              type="date"
              required
              value={draft.date}
              onChange={(event) => setDraft({ ...draft, date: event.target.value })}
            />
          </label>
          <label>
            Kind
            <select value={draft.kind} onChange={(event) => setDraft({ ...draft, kind: event.target.value })}>
              {KINDS.map((kind) => (
                <option key={kind}>{kind}</option>
              ))}
            </select>
          </label>
          <label>
            Description
            <input
              required
              value={draft.description}
              onChange={(event) => setDraft({ ...draft, description: event.target.value })}
            />
          </label>
          <label>
            Source
            <input required value={draft.source} onChange={(event) => setDraft({ ...draft, source: event.target.value })} />
          </label>
          <label>
            Underlying (blank for {EVERY})
            <input value={draft.underlying} onChange={(event) => setDraft({ ...draft, underlying: event.target.value })} />
          </label>
        </Fields>
        <Submit>
          <button type="submit" data-variant="primary">
            Enter the event
          </button>
        </Submit>
      </form>
      <Problems error={pages.error ?? add.error ?? remove.error} />
      <Panel title="Market events">
        <VirtualTable
          label="Market events"
          columns={columns}
          rows={rowsOf(pages.data)}
          rowKey={(row) => row.id}
          empty="No event is entered"
        />
      </Panel>
      <More pages={pages} noun="events" />
      {question}
    </section>
  )
}
