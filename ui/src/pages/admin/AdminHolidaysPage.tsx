import type { FormEvent } from 'react'
import { holidaysKey, useHolidays, useSend } from '../../api/queries/admin'
import type { HolidayRow } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Fields, Panel, Submit } from './Panel'
import { Problems, field } from './Problems'
import { WideTable } from './WideTable'
import { ReadFailure } from '../../components/ReadFailure'
interface NewHoliday {
  date: string
  exchange: string
  description: string
  source: string
}
export function AdminHolidaysPage() {
  const holidays = useHolidays()
  const { ask, question } = useConfirm()
  const add = useSend<NewHoliday, HolidayRow>('POST', () => '/api/v1/admin/holidays', (input) => input, [holidaysKey])
  const remove = useSend<HolidayRow, undefined>('DELETE', (row) => `/api/v1/admin/holidays/${row.id}`, () => undefined, [holidaysKey])
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const input = {
      date: field(form, 'date'),
      exchange: field(form, 'exchange'),
      description: field(form, 'description'),
      source: field(form, 'source'),
    }
    ask(`Enter the ${input.exchange} holiday on ${input.date}, ${input.description}.`, () => add.mutate(input))
  }
  const rows = holidays.data?.items ?? []
  return (
    <section className={styles.page} aria-label="Exchange holidays">
      <ReadFailure what="The holidays" query={holidays} />
      <form className={styles.form} onSubmit={submit} aria-label="Enter a holiday">
        <h2>Enter a holiday</h2>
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
            Description
            <input name="description" required />
          </label>
          <label>
            Source
            <input name="source" required />
          </label>
        </Fields>
        <Submit>
          <button type="submit" data-variant="primary">
            Enter the holiday
          </button>
        </Submit>
      </form>
      <Problems error={add.error ?? remove.error} />
      <Panel title="Exchange holidays">
        {holidays.data !== undefined && rows.length === 0 ? (
          <p>No holiday is entered, so the session holds work on every weekday.</p>
        ) : (
          <WideTable>
            <thead>
              <tr>
                <th>Date</th>
                <th>Exchange</th>
                <th>Description</th>
                <th>Source</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.id}>
                  <td>{row.date}</td>
                  <td>{row.exchange}</td>
                  <td>{row.description}</td>
                  <td>{row.source}</td>
                  <td>
                    <button
                      type="button"
                      onClick={() =>
                        ask(`Remove the ${row.exchange} holiday on ${row.date}, ${row.description}.`, () =>
                          remove.mutate(row),
                        )
                      }
                    >
                      Remove {row.exchange} {row.date}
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
