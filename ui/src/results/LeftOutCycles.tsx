import type { LeftOutCycle } from '../api/types'
import { formatRupees } from '../format/rupees'
import { istDateTime } from '../format/time'
import styles from '../styles/results.module.css'

function markText(cycle: LeftOutCycle) {
  if (cycle.last_mark_paise === null || cycle.last_mark_ts === null) {
    return 'it was never marked'
  }
  return `last known mark ${formatRupees(cycle.last_mark_paise)} at ${istDateTime(cycle.last_mark_ts)}`
}

export function LeftOutCycles({ cycles }: { cycles: LeftOutCycle[] | null | undefined }) {
  if (!cycles || cycles.length === 0) {
    return null
  }
  return (
    <div role="note" aria-label="Positions left out" className={styles.note}>
      An exit had no price, so all that was held with it is left out of every figure:
      <ul>
        {cycles.map((cycle) => (
          <li key={cycle.trades.join('-')}>
            entered {cycle.entered}, {cycle.legs.join(', ')}: {markText(cycle)}
          </li>
        ))}
      </ul>
    </div>
  )
}
