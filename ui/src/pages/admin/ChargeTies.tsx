import { useItems } from '../../api/queries/admin'
import type { ChargeRow } from '../../api/types/admin'
import styles from '../../styles/admin.module.css'
import { CHARGES } from './costSpecs'

const TRADE_BASES = new Set(['premium_turnover', 'turnover'])

function basisGroup(basis: string) {
  return TRADE_BASES.has(basis) ? 'trade' : basis
}

function together(a: ChargeRow, b: ChargeRow) {
  return (
    a.exchange === b.exchange &&
    a.instrument_kind === b.instrument_kind &&
    a.component === b.component &&
    a.effective_from === b.effective_from &&
    (a.side === b.side || a.side === 'both' || b.side === 'both') &&
    basisGroup(a.basis) === basisGroup(b.basis)
  )
}

export function chargeTies(rows: readonly ChargeRow[]) {
  return rows.flatMap((row, at) =>
    rows
      .slice(at + 1)
      .filter((other) => together(row, other))
      .map(
        (other) =>
          `${CHARGES.name(row)} and ${CHARGES.name(other)} apply to the same fills from one date: neither is used, so ${row.component} reads unknown on those fills until one is changed.`,
      ),
  )
}

export function ChargeTies() {
  const charges = useItems<ChargeRow>(CHARGES.queryKey, CHARGES.path)
  const lines = chargeTies(charges.data?.items ?? [])
  if (lines.length === 0) {
    return null
  }
  return (
    <div role="note" aria-label="Charge rows in force together" className={styles.problem}>
      {lines.map((line) => (
        <p key={line}>{line}</p>
      ))}
    </div>
  )
}
