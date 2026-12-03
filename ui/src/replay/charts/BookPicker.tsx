import styles from '../../styles/replayCharts.module.css'
import { type ChartSource, isBookSource } from './source'

const WHOLE_DAY = 'day'

interface BookPickerProps {
  source: ChartSource
  books: readonly number[]
  onSource: (source: ChartSource) => void
}

export function BookPicker({ source, books, onSource }: BookPickerProps) {
  if (source.kind !== 'strategy_mtm' || books.length === 0) {
    return null
  }
  const chosen = isBookSource(source) ? String(source.side) : WHOLE_DAY
  const pick = (value: string) => onSource(value === WHOLE_DAY ? { kind: 'strategy_mtm' } : { kind: 'strategy_mtm', side: Number(value) })
  return (
    <select aria-label="Book" className={styles.strike} value={chosen} onChange={(event) => pick(event.target.value)}>
      <option value={WHOLE_DAY}>Whole day</option>
      {books.map((side) => (
        <option key={side} value={side}>{`Side ${side + 1}'s book`}</option>
      ))}
    </select>
  )
}
