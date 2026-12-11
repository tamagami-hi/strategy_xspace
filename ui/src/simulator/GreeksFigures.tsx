import type { BookLeg } from '../api/types/book'
import type { Payoff } from '../api/types/payoff'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/simulator.module.css'
import { GREEKS, causesText, greekText, totalGreeks } from './greeks'

export function LotSwitch({ timesLot, onTimesLot }: { timesLot: boolean; onTimesLot: (timesLot: boolean) => void }) {
  return (
    <label className={styles.switch}>
      <input type="checkbox" checked={timesLot} onChange={(event) => onTimesLot(event.target.checked)} />
      <span>Multiply by the lot size</span>
    </label>
  )
}

interface GreeksFiguresProps {
  payoff: Payoff
  book: readonly BookLeg[]
  timesLot: boolean
  onTimesLot: (timesLot: boolean) => void
}

export function GreeksFigures({ payoff, book, timesLot, onTimesLot }: GreeksFiguresProps) {
  const total = totalGreeks(payoff, book, timesLot)
  return (
    <div className={styles.greeks}>
      {GREEKS.map(([name, label, places]) => (
        <div key={name} role="group" aria-label={label} className={styles.figure}>
          <span className={styles.label}>{label}</span>
          <strong data-unknown={total === null}>{total === null ? `${UNKNOWN}: ${causesText(payoff.greeks_unknown)}` : greekText(total[name], places)}</strong>
        </div>
      ))}
      <LotSwitch timesLot={timesLot} onTimesLot={onTimesLot} />
    </div>
  )
}
