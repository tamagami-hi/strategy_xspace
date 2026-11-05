import type { FormEvent } from 'react'
import { meKey, ratesKey, useRates, useSend } from '../../api/queries/admin'
import type { RateRow } from '../../api/types'
import { FailedRead } from '../../components/FailedRead'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Problems, field, optional } from './Problems'
import { WideTable } from './WideTable'
interface NewRate {
  effective_from: string
  rate_pct: string
  note: string | null
}
interface Correction {
  id: string
  rate_pct: string
  note: string
}
export function AdminRatesPage() {
  const rates = useRates()
  const { ask, question } = useConfirm()
  const enter = useSend<NewRate, RateRow>('POST', () => '/api/v1/admin/risk-free-rates', (input) => input, [ratesKey, meKey])
  const rows = rates.data?.items ?? []
  const correct = useSend<Correction, RateRow>(
    'PATCH',
    (input) => `/api/v1/admin/risk-free-rates/${input.id}`,
    ({ rate_pct, note }) => ({ rate_pct, note }),
    [ratesKey],
  )
  function submitEntry(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const input = { effective_from: field(form, 'effective_from'), rate_pct: field(form, 'rate_pct'), note: optional(form, 'note') }
    ask(`Enter the repo rate ${input.rate_pct}% from ${input.effective_from}.`, () => enter.mutate(input))
  }
  function submitCorrection(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const input = { id: field(form, 'id'), rate_pct: field(form, 'rate_pct'), note: field(form, 'note') }
    const row = rows.find((each) => String(each.id) === input.id)
    ask(`Correct the rate from ${row?.effective_from} to ${input.rate_pct}%: ${input.note}.`, () => correct.mutate(input))
  }
  return (
    <section className={styles.page} aria-label="Risk-free rate">
      <h2>The RBI repo rate</h2>
      <FailedRead what="The rates" error={rates.error} />
      <form className={styles.form} onSubmit={submitEntry} aria-label="Enter a rate">
        <label>
          From
          <input name="effective_from" type="date" required />
        </label>
        <label>
          Rate, %
          <input name="rate_pct" inputMode="decimal" required />
        </label>
        <label>
          Note
          <input name="note" />
        </label>
        <button type="submit">Enter the rate</button>
      </form>
      <Problems error={enter.error} />
      {rows.length > 0 && (
        <form className={styles.form} onSubmit={submitCorrection} aria-label="Correct a rate">
          <label>
            The row from
            <select name="id">
              {rows.map((row) => (
                <option key={row.id} value={row.id}>
                  {row.effective_from}
                </option>
              ))}
            </select>
          </label>
          <label>
            Corrected rate, %
            <input name="rate_pct" inputMode="decimal" required />
          </label>
          <label>
            Why
            <input name="note" required />
          </label>
          <button type="submit">Correct the rate</button>
        </form>
      )}
      <Problems error={correct.error} />
      <WideTable>
        <thead>
          <tr>
            <th>From</th>
            <th>Rate</th>
            <th>Entered by</th>
            <th>Note</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.id}>
              <td>{row.effective_from}</td>
              <td>{row.rate_pct}%</td>
              <td>{row.entered_by.username}</td>
              <td>{row.note ?? ''}</td>
            </tr>
          ))}
        </tbody>
      </WideTable>
      {question}
    </section>
  )
}
