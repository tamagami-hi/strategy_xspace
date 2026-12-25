import type { FormEvent } from 'react'
import type { UseQueryResult } from '@tanstack/react-query'
import { meKey, useSend } from '../../api/queries/admin'
import type { HolidayRow, Items } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Fields, Panel, Submit } from './Panel'
import { Problems, field } from './Problems'
import { WideTable } from './WideTable'
import { ReadFailure } from '../../components/ReadFailure'
export interface DayKind {
  path: string
  queryKey: string[]
  noun: string
  what: string
  title: string
  rows: string
  empty: string
  hint?: string
}
interface NewDay {
  date: string
  exchange: string
  description: string
  source: string
}
export function DayRows({ kind, days }: { kind: DayKind; days: UseQueryResult<Items<HolidayRow>> }) {
  const { ask, question } = useConfirm()
  const refresh = [kind.queryKey, meKey]
  const add = useSend<NewDay, HolidayRow>('POST', () => kind.path, (input) => input, refresh)
  const remove = useSend<HolidayRow, undefined>('DELETE', (row) => `${kind.path}/${row.id}`, () => undefined, refresh)
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const input = {
      date: field(form, 'date'),
      exchange: field(form, 'exchange'),
      description: field(form, 'description'),
      source: field(form, 'source'),
    }
    ask(`Enter the ${input.exchange} ${kind.noun} on ${input.date}, ${input.description}.`, () => add.mutate(input))
  }
  const rows = days.data?.items ?? []
  return (
    <>
      <ReadFailure what={kind.what} query={days} />
      <form className={styles.form} onSubmit={submit} aria-label={`Enter ${kind.title}`}>
        <h2>Enter {kind.title}</h2>
        {kind.hint === undefined ? null : <p className={styles.lead}>{kind.hint}</p>}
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
            Enter the {kind.noun}
          </button>
        </Submit>
      </form>
      <Problems error={add.error ?? remove.error} />
      <Panel title={kind.rows}>
        <WideTable label={kind.rows} empty={days.data !== undefined && rows.length === 0 ? kind.empty : undefined}>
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
                      ask(`Remove the ${row.exchange} ${kind.noun} on ${row.date}, ${row.description}.`, () =>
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
      </Panel>
      {question}
    </>
  )
}
