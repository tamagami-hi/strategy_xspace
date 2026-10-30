import type { FormEvent } from 'react'
import { holidaysKey, useHolidays, useSend } from '../../api/queries/admin'
import type { HolidayRow } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { Problems, field } from './Problems'
import { RateReminder } from './RateReminder'
interface NewHoliday {
  date: string
  exchange: string
  description: string
  source: string
}
export function AdminHolidaysPage() {
  const holidays = useHolidays()
  const add = useSend<NewHoliday, HolidayRow>('POST', () => '/api/v1/admin/holidays', (input) => input, [holidaysKey])
  const remove = useSend<number, undefined>('DELETE', (id) => `/api/v1/admin/holidays/${id}`, () => undefined, [holidaysKey])
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    add.mutate({
      date: field(form, 'date'),
      exchange: field(form, 'exchange'),
      description: field(form, 'description'),
      source: field(form, 'source'),
    })
  }
  const rows = holidays.data?.items ?? []
  return (
    <section className={styles.page} aria-label="Exchange holidays">
      <RateReminder />
      <h2>Exchange holidays</h2>
      {holidays.isSuccess && rows.length === 0 && (
        <p>No holiday is entered, so the session holds work on every weekday.</p>
      )}
      <form className={styles.form} onSubmit={submit} aria-label="Enter a holiday">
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
        <button type="submit">Enter the holiday</button>
      </form>
      <Problems error={add.error ?? remove.error} />
      <table className={styles.table}>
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
                <button type="button" onClick={() => remove.mutate(row.id)}>
                  Remove {row.exchange} {row.date}
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  )
}
