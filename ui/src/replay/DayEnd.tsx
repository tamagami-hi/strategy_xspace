import type { MetricKey } from '../api/types'
import type { ReplaySummary } from '../api/types/replay'
import { valueText } from '../results/Tiles'
import styles from '../styles/replay.module.css'

const LINES: [MetricKey, string][] = [
  ['net_pnl', 'Net P&L'],
  ['gross_pnl', 'Gross P&L'],
  ['charges', 'Charges'],
  ['trades', 'Trades'],
]
const EXCL_BROKERAGE = 'excl. brokerage'

export function DayEnd({ summary }: { summary: ReplaySummary }) {
  return (
    <div role="status" aria-label="End of the day" className={styles.ended}>
      <strong>The day has ended</strong>
      {LINES.map(([key, label]) => {
        const metric = summary[key]
        return (
          metric && (
            <span key={key}>
              {label} {valueText(metric)}
              {key === 'net_pnl' && ` ${EXCL_BROKERAGE}`}
            </span>
          )
        )
      })}
    </div>
  )
}
