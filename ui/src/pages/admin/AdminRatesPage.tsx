import type { FormEvent } from 'react'
import { meKey, ratesKey, useRates, useSend } from '../../api/queries/admin'
import type { RateRow } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Fields, Panel, Submit } from './Panel'
import { Problems, field, optional } from './Problems'
import { WideTable } from './WideTable'
import { ReadFailure } from '../../components/ReadFailure'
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
      <ReadFailure what="The rates" query={rates} />
      <form className={styles.form} onSubmit={submitEntry} aria-label="Enter a rate">
        <h2>Enter a rate</h2>
        <Fields>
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
        </Fields>
        <Submit>
          <button type="submit" data-variant="primary">
            Enter the rate
          </button>
        </Submit>
      </form>
      <Problems error={enter.error} />
      {(rates.isPending || rows.length > 0) && (
        <form className={styles.form} onSubmit={submitCorrection} aria-label="Correct a rate">
          <h2>Correct a rate</h2>
          <Fields>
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
          </Fields>
          <Submit>
            <button type="submit" data-variant="primary" disabled={rows.length === 0}>
              Correct the rate
            </button>
          </Submit>
        </form>
      )}
      <Problems error={correct.error} />
      <Panel title="The RBI repo rate">
        {rates.data !== undefined && rows.length === 0 ? (
          <p className={styles.note}>No rate is entered</p>
        ) : (
          <WideTable>
            <thead>
              <tr>
                <th>From</th>
                <th className={styles.figure}>Rate</th>
                <th>Entered by</th>
                <th>Note</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.id}>
                  <td>{row.effective_from}</td>
                  <td className={styles.figure}>{row.rate_pct}%</td>
                  <td>{row.entered_by.username}</td>
                  <td>{row.note ?? ''}</td>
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
