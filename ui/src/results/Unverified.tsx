import type { ChargeRowUsed, LotSizeRowUsed, Metrics } from '../api/types'
import { WarningIcon } from '../components/icons'
import { kindName, partName } from '../format/causes'
import styles from '../styles/results.module.css'
import { UNVERIFIED } from './Tiles'

function lotsText(lots: LotSizeRowUsed[]) {
  const named = lots
    .filter((lot) => !lot.verified)
    .map((lot) => `${lot.lot_size}, ${lot.underlying} ${kindName(lot.instrument_kind)}, from the expiry ${lot.first_expiry}`)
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
    .map((row) => `${partName(row.component)} (${row.exchange} ${kindName(row.instrument_kind)}, ${row.side}, from ${row.effective_from})`)
  return `Charged from unverified rates${named.length > 0 ? `: ${named.join('; ')}` : ''}`
}

export function Unverified({
  metrics,
  rows,
  lots,
}: {
  metrics: Metrics
  rows: ChargeRowUsed[]
  lots: LotSizeRowUsed[]
}) {
  const named = [lotsText(lots), chargesText(metrics, rows)].filter((text) => text !== null)
  if (named.length === 0) {
    return null
  }
  return (
    <p role="note" className={styles.unverified}>
      <WarningIcon />
      {named.join('. ')}
    </p>
  )
}
