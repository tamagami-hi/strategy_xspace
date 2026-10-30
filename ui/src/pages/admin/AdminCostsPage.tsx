import type { FormEvent } from 'react'
import { plansKey, usePlans, useSend } from '../../api/queries/admin'
import type { PlanRow } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { Problems, field, optional, whole } from './Problems'
import { RateReminder } from './RateReminder'
const KINDS = ['index_option', 'index_future', 'stock_future', 'equity_intraday', 'equity_delivery']
interface NewPlan {
  name: string
  instrument_kind: string
  per_order_paise: number | null
  pct: string | null
  cap_paise: number | null
  effective_from: string
  note: string | null
}
export function AdminCostsPage() {
  const plans = usePlans()
  const add = useSend<NewPlan, PlanRow>('POST', () => '/api/v1/admin/brokerage-plans', (input) => input, [plansKey])
  const verify = useSend<number, PlanRow>(
    'POST',
    (id) => `/api/v1/admin/brokerage-plans/${id}/verify`,
    () => ({}),
    [plansKey],
  )
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    add.mutate({
      name: field(form, 'name'),
      instrument_kind: field(form, 'instrument_kind'),
      per_order_paise: whole(form, 'per_order_paise'),
      pct: optional(form, 'pct'),
      cap_paise: whole(form, 'cap_paise'),
      effective_from: field(form, 'effective_from'),
      note: optional(form, 'note'),
    })
  }
  return (
    <section className={styles.page} aria-label="Brokerage plans">
      <RateReminder />
      <h2>Brokerage plans</h2>
      <form className={styles.form} onSubmit={submit} aria-label="Enter a brokerage plan">
        <label>
          Name
          <input name="name" required />
        </label>
        <label>
          Instrument kind
          <select name="instrument_kind">
            {KINDS.map((kind) => (
              <option key={kind}>{kind}</option>
            ))}
          </select>
        </label>
        <label>
          Per order, paise
          <input name="per_order_paise" inputMode="numeric" />
        </label>
        <label>
          Percentage of turnover, %
          <input name="pct" inputMode="decimal" />
        </label>
        <label>
          Cap per order, paise
          <input name="cap_paise" inputMode="numeric" />
        </label>
        <label>
          From
          <input name="effective_from" type="date" required />
        </label>
        <label>
          Note
          <input name="note" />
        </label>
        <button type="submit">Enter the plan</button>
      </form>
      <Problems error={add.error ?? verify.error} />
      <table className={styles.table}>
        <thead>
          <tr>
            <th>Name</th>
            <th>Kind</th>
            <th>Per order</th>
            <th>%</th>
            <th>Cap</th>
            <th>From</th>
            <th>Verified</th>
          </tr>
        </thead>
        <tbody>
          {plans.data?.items.map((plan) => (
            <tr key={plan.id}>
              <td>{plan.name}</td>
              <td>{plan.instrument_kind}</td>
              <td>{plan.per_order_paise ?? ''}</td>
              <td>{plan.pct ?? ''}</td>
              <td>{plan.cap_paise ?? ''}</td>
              <td>{plan.effective_from}</td>
              <td>
                {plan.verified ? (
                  'verified'
                ) : (
                  <button type="button" onClick={() => verify.mutate(plan.id)}>
                    Verify {plan.name}
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  )
}
