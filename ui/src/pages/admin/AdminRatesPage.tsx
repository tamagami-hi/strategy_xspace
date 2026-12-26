import { type FormEvent, useRef, useState } from 'react'
import { meKey, ratesKey, useRateImport, useRates, useSend } from '../../api/queries/admin'
import type { RateRow } from '../../api/types'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Fields, Submit } from './Panel'
import { Problems, field, optional } from './Problems'
import { type CorrectionDraft, type EntryDraft, RateDisagreements } from './RateDisagreements'
import { RateAnswer } from './RateAnswer'
import { RateImport } from './RateImport'
import { RateRows } from './RateRows'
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
interface Drafted<Draft> {
  draft: Draft
  times: number
}
const BLANK_ENTRY: EntryDraft = { effective_from: '', rate_pct: '', note: '' }
function useDraft<Draft>(blank: Draft) {
  const [drafted, setDrafted] = useState<Drafted<Draft>>({ draft: blank, times: 0 })
  return [drafted, (draft: Draft) => setDrafted((was) => ({ draft, times: was.times + 1 }))] as const
}
function focusFirstEmpty(form: HTMLFormElement | null) {
  const inputs = Array.from(form?.querySelectorAll<HTMLInputElement>('input') ?? [])
  ;(inputs.find((input) => input.value === '') ?? inputs[0])?.focus()
}
export function AdminRatesPage() {
  const rates = useRates()
  const imported = useRateImport()
  const { ask, question } = useConfirm()
  const enter = useSend<NewRate, RateRow>('POST', () => '/api/v1/admin/risk-free-rates', (input) => input, [ratesKey, meKey])
  const rows = rates.data?.items ?? []
  const correct = useSend<Correction, RateRow>(
    'PATCH',
    (input) => `/api/v1/admin/risk-free-rates/${input.id}`,
    ({ rate_pct, note }) => ({ rate_pct, note }),
    [ratesKey, meKey],
  )
  const [entry, setEntry] = useDraft(BLANK_ENTRY)
  const [correction, setCorrection] = useDraft<CorrectionDraft | null>(null)
  const entryForm = useRef<HTMLFormElement>(null)
  const correctionForm = useRef<HTMLFormElement>(null)
  const fixes = {
    enter: (draft: EntryDraft) => {
      setEntry(draft)
      requestAnimationFrame(() => focusFirstEmpty(entryForm.current))
    },
    correct: (draft: CorrectionDraft) => {
      setCorrection(draft)
      requestAnimationFrame(() => focusFirstEmpty(correctionForm.current))
    },
  }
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
  const corrected = correction.draft
  const settled = !rates.isPending && !imported.isPending
  return (
    <section className={styles.page} aria-label="Risk-free rate">
      <ReadFailure what="The rates" query={rates} />
      <ReadFailure what="The rate import" query={imported} />
      {settled && (
        <>
          {imported.data && <RateAnswer check={imported.data.check} />}
          <div className={styles.sections}>
            <RateImport state={imported.data} />
            {imported.data && <RateDisagreements state={imported.data} fixes={fixes} />}
          </div>
          <form key={`entry-${entry.times}`} ref={entryForm} className={styles.form} onSubmit={submitEntry} aria-label="Enter a rate">
            <h2>Enter a rate</h2>
            <Fields>
              <label>
                From
                <input name="effective_from" type="date" required defaultValue={entry.draft.effective_from} />
              </label>
              <label>
                Rate, %
                <input name="rate_pct" inputMode="decimal" required defaultValue={entry.draft.rate_pct} />
              </label>
              <label>
                Note
                <input name="note" defaultValue={entry.draft.note} />
              </label>
            </Fields>
            <Submit>
              <button type="submit" data-variant="primary">
                Enter the rate
              </button>
            </Submit>
          </form>
          <Problems error={enter.error} />
          {rows.length > 0 && (
            <form
              key={`correction-${correction.times}`}
              ref={correctionForm}
              className={styles.form}
              onSubmit={submitCorrection}
              aria-label="Correct a rate"
            >
              <h2>Correct a rate</h2>
              <Fields>
                <label>
                  The row from
                  <select name="id" defaultValue={corrected === null ? undefined : String(corrected.id)}>
                    {rows.map((row) => (
                      <option key={row.id} value={row.id}>
                        {row.effective_from}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Corrected rate, %
                  <input name="rate_pct" inputMode="decimal" required defaultValue={corrected?.rate_pct ?? ''} />
                </label>
                <label>
                  Why
                  <input name="note" required defaultValue={corrected?.note ?? ''} />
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
          <RateRows rows={rows} read={rates.data !== undefined} state={imported.data} />
        </>
      )}
      {question}
    </section>
  )
}
