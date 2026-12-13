import { type FormEvent } from 'react'
import { eventSpansKey, useItems, useSend } from '../../api/queries/admin'
import type { EventSpanRow, NewEventSpan } from '../../api/types/admin'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Fields, Panel, Submit } from './Panel'
import { Problems } from './Problems'
import { useKept } from '../shell/kept'

const SPANS = '/api/v1/admin/market-event-spans'
const BLANK: NewEventSpan = { first_day: '', last_day: '', source: '' }
const NONE_ENTERED = 'No span is entered, so P&L by event day reads unknown on every day no event lists'

function named(span: NewEventSpan) {
  return `${span.first_day} to ${span.last_day}`
}

export function EventSpans() {
  const spans = useItems<EventSpanRow>(eventSpansKey, SPANS)
  const { ask, question } = useConfirm()
  const add = useSend<NewEventSpan, EventSpanRow>(
    'POST',
    () => SPANS,
    (input) => input,
    [eventSpansKey],
  )
  const remove = useSend<EventSpanRow, undefined>(
    'DELETE',
    (row) => `${SPANS}/${row.id}`,
    () => undefined,
    [eventSpansKey],
  )
  const [draft, setDraft] = useKept('admin:events:span', BLANK)
  const rows = spans.data?.items ?? []
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const input = { ...draft, source: draft.source.trim() }
    ask(`Enter ${named(input)} as listed in full: every event day in it is entered.`, () =>
      add.mutate(input, { onSuccess: () => setDraft(BLANK) }),
    )
  }
  return (
    <>
      <p className={styles.lead}>
        A span says the calendar lists every event day inside it. P&L by event day reads a day as no event only inside a
        span, and unknown on a day neither a span nor an event covers.
      </p>
      <form className={styles.form} onSubmit={submit} aria-label="Enter a span listed in full">
        <h2>Enter a span listed in full</h2>
        <Fields>
          <label>
            First day
            <input
              type="date"
              required
              value={draft.first_day}
              onChange={(event) => setDraft({ ...draft, first_day: event.target.value })}
            />
          </label>
          <label>
            Last day
            <input
              type="date"
              required
              value={draft.last_day}
              onChange={(event) => setDraft({ ...draft, last_day: event.target.value })}
            />
          </label>
          <label>
            Source of the span
            <input
              required
              value={draft.source}
              onChange={(event) => setDraft({ ...draft, source: event.target.value })}
            />
          </label>
        </Fields>
        <Submit>
          <button type="submit" data-variant="primary">
            Enter the span
          </button>
        </Submit>
      </form>
      <Problems error={spans.error ?? add.error ?? remove.error} />
      <Panel title="Spans listed in full">
        {rows.length === 0 ? (
          <p className={styles.note}>{spans.data === undefined ? '' : NONE_ENTERED}</p>
        ) : (
          <table className={styles.table} aria-label="Spans listed in full">
            <thead>
              <tr>
                <th>First day</th>
                <th>Last day</th>
                <th>Source</th>
                <th>Entered by</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.id}>
                  <td>{row.first_day}</td>
                  <td>{row.last_day}</td>
                  <td>{row.source}</td>
                  <td>{row.entered_by.username}</td>
                  <td>
                    <button
                      type="button"
                      aria-label={`Remove the span ${named(row)}`}
                      onClick={() => ask(`Remove the span ${named(row)}.`, () => remove.mutate(row))}
                    >
                      Remove
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Panel>
      {question}
    </>
  )
}
