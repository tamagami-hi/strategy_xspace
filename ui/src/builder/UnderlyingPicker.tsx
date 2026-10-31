import { useUnderlyings } from '../api/queries/strategies'
import type { Reason, UnderlyingEntry } from '../api/types'
import styles from '../styles/builder.module.css'

export const OPTIONS_ONLY = 'the builder trades index options until B5 builds futures and equity legs'

export interface Choice {
  entry: UnderlyingEntry
  selectable: boolean
  reasons: string[]
  summary: string
}

function messages(reasons: Reason[] | undefined) {
  return (reasons ?? []).map((reason) => reason.message)
}

export function choiceOf(entry: UnderlyingEntry): Choice {
  const options = entry.instruments.find((each) => each.instrument === 'options')
  const reasons = [...new Set([...messages(entry.reasons), ...messages(options?.reasons)])]
  if (!options && reasons.length === 0) {
    reasons.push(OPTIONS_ONLY)
  }
  const selectable = entry.kind === 'index' && options?.backtestable === true
  const exchange = entry.exchange ?? 'no exchange'
  const days = options
    ? `options ${options.first_date ?? '?'} to ${options.last_date ?? '?'}, ${options.days} days, ${options.trusted_days ?? 0} trusted`
    : 'no options'
  return { entry, selectable, reasons, summary: `${entry.kind}, ${exchange}, ${days}` }
}

export function UnderlyingPicker({ value, onChange }: { value: string; onChange: (name: string) => void }) {
  const catalogue = useUnderlyings()
  if (catalogue.isPending) {
    return <p className={styles.note}>Reading what can be backtested…</p>
  }
  if (catalogue.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {catalogue.error.message}
      </p>
    )
  }
  return (
    <div className={styles.picker} role="radiogroup" aria-label="Underlying">
      {catalogue.data.underlyings.map(choiceOf).map((choice) => (
        <div key={choice.entry.name} className={styles.choice}>
          <label>
            <input
              type="radio"
              name="underlying"
              value={choice.entry.name}
              checked={value === choice.entry.name}
              disabled={!choice.selectable}
              onChange={() => onChange(choice.entry.name)}
            />
            {choice.entry.name}
          </label>
          <span className={styles.note}>{choice.summary}</span>
          {choice.reasons.length > 0 && (
            <ul className={styles.reasons} aria-label={`Why ${choice.entry.name} cannot be backtested`}>
              {choice.reasons.map((reason) => (
                <li key={reason}>{reason}</li>
              ))}
            </ul>
          )}
        </div>
      ))}
    </div>
  )
}
