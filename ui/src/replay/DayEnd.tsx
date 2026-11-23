import type { MetricKey } from '../api/types'
import type { ReplaySummary } from '../api/types/replay'
import type { Unknowns } from '../api/types/unknowns'
import { WarningIcon } from '../components/icons'
import { causesOf } from '../format/causes'
import { EXCL_BROKERAGE, valueText } from '../results/Tiles'
import styles from '../styles/replay.module.css'
import { toneOf } from './tone'

const LINES: [MetricKey, string][] = [
  ['net_pnl', 'Net P&L'],
  ['gross_pnl', 'Gross P&L'],
  ['charges', 'Charges'],
  ['trades', 'Trades'],
]
const TONED: ReadonlySet<MetricKey> = new Set(['net_pnl', 'gross_pnl'])

function excluded(key: MetricKey, summary: ReplaySummary) {
  return key === 'net_pnl' && summary.labels?.includes(EXCL_BROKERAGE) !== false
}

function Figure({ name, label, summary }: { name: MetricKey; label: string; summary: ReplaySummary }) {
  const metric = summary[name]
  if (!metric) {
    return null
  }
  const tone = TONED.has(name) && typeof metric.value === 'number' ? toneOf(metric.value) : undefined
  return (
    <div role="group" aria-label={label}>
      <span className={styles.label}>{label}</span>{' '}
      <strong className={styles.value} data-tone={tone}>
        {valueText(metric)}
      </strong>
      {excluded(name, summary) && <span className={styles.basis}> {EXCL_BROKERAGE}</span>}
    </div>
  )
}

export function DayEnd({ summary, unknown = null }: { summary: ReplaySummary; unknown?: Unknowns | null }) {
  const why = causesOf(unknown ?? undefined, 'net_pnl')
  return (
    <div role="status" aria-label="End of the day" className={styles.ended}>
      <strong>The day has ended</strong>
      <div className={styles.figures}>
        {LINES.map(([key, label]) => (
          <Figure key={key} name={key} label={label} summary={summary} />
        ))}
      </div>
      {why && (
        <p className={styles.why}>
          <WarningIcon />
          <span>{why}</span>
        </p>
      )}
    </div>
  )
}
