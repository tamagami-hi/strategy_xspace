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
  const lot = lotsText(lots)
  const charges = chargesText(metrics, rows)
  const named = [lot, charges].filter((text) => text !== null)
  if (named.length === 0) {
    return null
  }
  const which = [lot === null ? '' : 'lot sizes', charges === null ? '' : 'charge rates'].filter(Boolean).join(' and ')
  return (
    <details role="note" aria-label="Rates not verified" className={styles.unverifiedRates}>
      <summary>
        <WarningIcon />
        Some of the {which} used here are not verified yet
      </summary>
      <p>{named.join('. ')}</p>
    </details>
  )
}
