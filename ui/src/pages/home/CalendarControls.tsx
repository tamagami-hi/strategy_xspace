import { FailedRead } from '../../components/FailedRead'
import type { Reread } from '../../components/ReadAgain'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/calendar.module.css'
import type { ChainName } from './calendarDays'

interface Retryable extends Reread {
  refetch: () => Promise<unknown>
}

interface PickerProps {
  names: readonly ChainName[]
  value: string | null
  placeholder: string
  onChange: (name: string) => void
}

export function UnderlyingPicker({ names, value, placeholder, onChange }: PickerProps) {
  return (
    <label className={styles.picker}>
      Underlying
      <select value={value ?? ''} disabled={names.length === 0} onChange={(event) => onChange(event.target.value)}>
        {names.length === 0 ? (
          <option value="">{placeholder}</option>
        ) : (
          names.map(({ name, label }) => (
            <option key={name} value={name}>
              {label}
            </option>
          ))
        )}
      </select>
    </label>
  )
}

export function ReadOrRetry({ what, retry, query }: { what: string; retry: string; query: Retryable }) {
  return (
    <ReadFailure
      what={what}
      query={query}
      alone={(error) => (
        <div className={styles.unread}>
          <FailedRead what={what} error={error} />
          <button type="button" onClick={() => void query.refetch()}>
            {retry}
          </button>
        </div>
      )}
    />
  )
}
