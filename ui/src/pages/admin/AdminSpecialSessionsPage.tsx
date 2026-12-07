import type { FormEvent } from 'react'
import { specialSessionsKey, useSend, useSpecialSessions } from '../../api/queries/admin'
import type { SpecialSessionRow } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { ReadFailure } from '../../components/ReadFailure'
import { useConfirm } from './Confirm'
import { Fields, Panel, Submit } from './Panel'
import { Problems, field } from './Problems'
import { WideTable } from './WideTable'

interface NewSpecialSession {
  date: string
  exchange: string
  segment: string
  open: string
  close: string
  label: string
  source: string
  note: string
}

const PATH = '/api/v1/admin/special-sessions'

function named(row: { exchange: string; segment: string }) {
  return `${row.exchange} ${row.segment}`
}

export function AdminSpecialSessionsPage() {
  const sessions = useSpecialSessions()
  const { ask, question } = useConfirm()
  const add = useSend<NewSpecialSession, SpecialSessionRow>('POST', () => PATH, (input) => input, [specialSessionsKey])
  const remove = useSend<SpecialSessionRow, undefined>('DELETE', (row) => `${PATH}/${row.id}`, () => undefined, [
    specialSessionsKey,
  ])
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const input = {
      date: field(form, 'date'),
      exchange: field(form, 'exchange'),
      segment: field(form, 'segment'),
      open: field(form, 'open'),
      close: field(form, 'close'),
      label: field(form, 'label'),
      source: field(form, 'source'),
      note: field(form, 'note'),
    }
    const hours = `${input.open} to ${input.close}`
    ask(`Enter the ${named(input)} special session on ${input.date}, ${hours}, ${input.label}.`, () => add.mutate(input))
  }
  const rows = sessions.data?.items ?? []
  return (
    <section className={styles.page} aria-label="Special sessions">
      <ReadFailure what="The special sessions" query={sessions} />
      <form className={styles.form} onSubmit={submit} aria-label="Enter a special session">
        <h2>Enter a special session</h2>
        <Fields>
          <label>
            Date
            <input name="date" type="date" required />
          </label>
          <label>
            Exchange
            <select name="exchange">
              <option>NSE</option>
              <option>BSE</option>
            </select>
          </label>
          <label>
            Segment
            <select name="segment">
              <option value="fo">fo</option>
              <option value="cm">cm</option>
            </select>
          </label>
          <label>
            Opens
            <input name="open" type="time" step="1" required />
          </label>
          <label>
            Closes
            <input name="close" type="time" step="1" required />
          </label>
          <label>
            Label
            <input name="label" required />
          </label>
          <label>
            Source
            <input name="source" required />
          </label>
          <label>
            Note
            <input name="note" />
          </label>
        </Fields>
        <Submit>
          <button type="submit" data-variant="primary">
            Enter the special session
          </button>
        </Submit>
      </form>
      <Problems error={add.error ?? remove.error} />
      <Panel title="Special sessions">
        {sessions.data !== undefined && rows.length === 0 ? (
          <p>No special session is entered, so every day runs in the regular session in force.</p>
        ) : (
          <WideTable>
            <thead>
              <tr>
                <th>Date</th>
                <th>Exchange</th>
                <th>Hours</th>
                <th>Label</th>
                <th>Source</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.id}>
                  <td>{row.date}</td>
                  <td>{named(row)}</td>
                  <td>{`${row.open} to ${row.close}`}</td>
                  <td>{row.label}</td>
                  <td>{row.source}</td>
                  <td>
                    <button
                      type="button"
                      onClick={() =>
                        ask(`Remove the ${named(row)} special session on ${row.date}, ${row.label}.`, () =>
                          remove.mutate(row),
                        )
                      }
                    >
                      Remove {named(row)} {row.date}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </WideTable>
        )}
      </Panel>
      {question}
    </section>
  )
}
