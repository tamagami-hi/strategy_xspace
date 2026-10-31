import type { ChargeRowUsed, LotSizeRowUsed, Metric, MetricKey, Metrics } from '../api/types'
import { formatRupees } from '../format/rupees'
import styles from '../styles/results.module.css'

export const EXCL_BROKERAGE = 'excl. brokerage'
export const UNVERIFIED = 'charges from unverified rates'
export const SLIPPAGE_UNSET = 'slippage % not set'

const TILES: [MetricKey, string, string][] = [
  ['net_pnl', 'Net P&L', 'days'],
  ['gross_pnl', 'Gross P&L', 'days'],
  ['charges', 'Charges', 'fills'],
  ['slippage_measured', 'Spread slippage', 'fills'],
  ['slippage_pct', 'Percentage slippage', 'fills'],
  ['trades', 'Trades', 'trades'],
  ['days_traded', 'Days traded', 'days'],
  ['win_rate', 'Win rate', 'trades'],
  ['avg_win', 'Average win', 'wins'],
  ['avg_loss', 'Average loss', 'losses'],
  ['best_day', 'Best day', 'days'],
  ['worst_day', 'Worst day', 'days'],
  ['max_drawdown', 'Maximum drawdown', 'days'],
]

export function valueText(metric: Metric) {
  if (metric.value === null) {
    return 'unknown'
  }
  if (metric.unit === 'paise') {
    return formatRupees(metric.value)
  }
  if (metric.unit === 'ratio') {
    return `${(metric.value * 100).toFixed(1)}%`
  }
  return String(metric.value)
}

function detailOf(key: MetricKey, metrics: Metrics) {
  const metric = metrics[key]
  if (key === 'days_traded') {
    return `of ${metrics.days_total.value ?? 'unknown'} days covered`
  }
  if (key === 'net_pnl' && metrics.labels.includes(EXCL_BROKERAGE)) {
    return EXCL_BROKERAGE
  }
  if (metric.date) {
    return metric.date
  }
  if (metric.episode?.start) {
    const recovery = metric.episode.recovery ?? 'not yet recovered'
    return `${metric.episode.start} to ${metric.episode.trough ?? '?'}, ${recovery}`
  }
  return ''
}

export function Tiles({ metrics }: { metrics: Metrics }) {
  const unset = metrics.labels.includes(SLIPPAGE_UNSET)
  return (
    <div className={styles.tiles} aria-label="Headline metrics">
      {TILES.map(([key, label, sample]) => {
        const metric = metrics[key]
        const value = key === 'slippage_pct' && unset ? 'unset' : valueText(metric)
        return (
          <div key={key} className={styles.tile} role="group" aria-label={label}>
            <span className={styles.label}>{label}</span>
            <strong>{value}</strong>
            <span className={styles.sample}>
              {metric.n} {sample}
              {detailOf(key, metrics) && ` · ${detailOf(key, metrics)}`}
            </span>
          </div>
        )
      })}
    </div>
  )
}

function lotsText(lots: LotSizeRowUsed[]) {
  const named = lots
    .filter((lot) => !lot.verified)
    .map((lot) => `${lot.lot_size}, ${lot.underlying} ${lot.instrument_kind}, from the expiry ${lot.first_expiry}`)
  if (named.length === 0) {
    return null
  }
  const rows = named.length === 1 ? 'Lot size from an unverified row' : 'Lot sizes from unverified rows'
  return `${rows}: ${named.join('; ')}`
}

function chargesText(metrics: Metrics, rows: ChargeRowUsed[]) {
  if (!metrics.labels.includes(UNVERIFIED)) {
    return null
  }
  const named = rows
    .filter((row) => !row.verified)
    .map((row) => `${row.component} (${row.exchange} ${row.instrument_kind}, ${row.side}, from ${row.effective_from})`)
  return `Charged from unverified rates${named.length > 0 ? `: ${named.join('; ')}` : ''}`
}

export function Unverified({ metrics, rows, lots }: { metrics: Metrics; rows: ChargeRowUsed[]; lots: LotSizeRowUsed[] }) {
  const named = [lotsText(lots), chargesText(metrics, rows)].filter((text) => text !== null)
  if (named.length === 0) {
    return null
  }
  return (
    <p role="note" className={styles.unverified}>
      {named.join('. ')}
    </p>
  )
}
