import type { DayRow } from '../api/types'
import { counted } from '../format/counts'
import { isLost } from '../format/dayStatus'
import styles from '../styles/results.module.css'

export function LostDays({ days }: { days: DayRow[] | undefined }) {
  const lost = (days ?? []).filter(isLost).map((day) => day.date)
  if (lost.length === 0) {
    return null
  }
  const [whose, they] = lost.length === 1 ? ['its', 'it is'] : ['their', 'they are']
  return (
    <p role="note" aria-label="Days left out" className={styles.note}>
      The market data of {counted(lost.length, 'days')} was lost before {whose} exits could be priced, so {they} left out of
      every figure: {lost.join(', ')}
    </p>
  )
}
