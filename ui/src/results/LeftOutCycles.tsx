import type { LeftOutCycle } from '../api/types'
import { formatRupees } from '../format/rupees'
import { istDateTime } from '../format/time'
import styles from '../styles/results.module.css'

const UNPRICED = 'An exit had no price, so all that was held with it is left out of every figure:'
const ACROSS_SPLIT =
  'A split or bonus came while these were held, so their prices are on two scales and they are left out of every figure:'

function markText(cycle: LeftOutCycle) {
  if (cycle.last_mark_paise === null || cycle.last_mark_ts === null) {
    return 'it was never marked'
  }
  return `last known mark ${formatRupees(cycle.last_mark_paise)} at ${istDateTime(cycle.last_mark_ts)}`
}

function CycleList({ why, cycles }: { why: string; cycles: LeftOutCycle[] }) {
  if (cycles.length === 0) {
    return null
  }
  return (
    <>
      {why}
      <ul>
        {cycles.map((cycle) => (
          <li key={cycle.trades.join('-')}>
            entered {cycle.entered}, {cycle.legs.join(', ')}: {cycle.reason ? `${cycle.reason}, ` : ''}
            {markText(cycle)}
          </li>
        ))}
      </ul>
    </>
  )
}

export function LeftOutCycles({ cycles }: { cycles: LeftOutCycle[] | null | undefined }) {
  if (!cycles || cycles.length === 0) {
    return null
  }
  return (
    <div role="note" aria-label="Positions left out" className={styles.note}>
      <CycleList why={UNPRICED} cycles={cycles.filter((cycle) => !cycle.reason)} />
      <CycleList why={ACROSS_SPLIT} cycles={cycles.filter((cycle) => cycle.reason)} />
    </div>
  )
}
