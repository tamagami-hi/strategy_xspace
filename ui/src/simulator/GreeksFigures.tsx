import type { Payoff } from '../api/types/payoff'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/simulator.module.css'
import { GREEKS, PER_LOT_SIZE, causesText, greekText, totalGreeks } from './greeks'

export function LotSwitch({ timesLot, onTimesLot }: { timesLot: boolean; onTimesLot: (timesLot: boolean) => void }) {
  return (
    <label className={styles.switch}>
      <input type="checkbox" checked={timesLot} onChange={(event) => onTimesLot(event.target.checked)} />
      <span>Whole position (lots × lot size)</span>
    </label>
  )
}

interface GreeksFiguresProps {
  payoff: Payoff
  timesLot: boolean
  onTimesLot: (timesLot: boolean) => void
}

export function GreeksFigures({ payoff, timesLot, onTimesLot }: GreeksFiguresProps) {
  const total = totalGreeks(payoff, timesLot)
  return (
    <div className={styles.greeks}>
      {GREEKS.map(([name, label, places]) => (
        <div key={name} role="group" aria-label={label} className={styles.figure}>
          <span className={styles.label}>{label}</span>
          <strong data-unknown={total === null}>{total === null ? `${UNKNOWN}: ${causesText(payoff.greeks_unknown)}` : greekText(total[name], places)}</strong>
        </div>
      ))}
      {timesLot ? null : <span className={styles.muted}>Totals {PER_LOT_SIZE}</span>}
      <LotSwitch timesLot={timesLot} onTimesLot={onTimesLot} />
    </div>
  )
}
