import type { MetricKey } from '../api/types'
import type { ReplaySummary } from '../api/types/replay'
import type { Unknowns } from '../api/types/unknowns'
import { causesOf } from '../format/causes'
import { EXCL_BROKERAGE, valueText } from '../results/Tiles'
import styles from '../styles/replay.module.css'

const LINES: [MetricKey, string][] = [
  ['net_pnl', 'Net P&L'],
  ['gross_pnl', 'Gross P&L'],
  ['charges', 'Charges'],
  ['trades', 'Trades'],
]

function excluded(key: MetricKey, summary: ReplaySummary) {
  return key === 'net_pnl' && summary.labels?.includes(EXCL_BROKERAGE) !== false
}

export function DayEnd({ summary, unknown = null }: { summary: ReplaySummary; unknown?: Unknowns | null }) {
  const why = causesOf(unknown ?? undefined, 'net_pnl')
  return (
    <div role="status" aria-label="End of the day" className={styles.ended}>
      <strong>The day has ended</strong>
      {LINES.map(([key, label]) => {
        const metric = summary[key]
        return (
          metric && (
            <span key={key}>
              {label} {valueText(metric)}
              {excluded(key, summary) && ` ${EXCL_BROKERAGE}`}
            </span>
          )
        )
      })}
      {why && <span>{why}</span>}
    </div>
  )
}
