import type { Payoff } from '../api/types/payoff'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/simulator.module.css'
import { GREEKS, PER_LOT_SIZE, causesText, greekText, totalGreeks } from './greeks'
import { PayoffFigure, tipOf } from './PayoffFigure'

const WHOLE_POSITION = 'Total for the whole position (lots × lot size)'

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
  const tip = tipOf(total === null ? causesText(payoff.greeks_unknown) : null, timesLot ? WHOLE_POSITION : `Total ${PER_LOT_SIZE}`)
  return (
    <div className={styles.greeks}>
      {GREEKS.map(([name, label, places]) => (
        <PayoffFigure key={name} label={label} text={total === null ? UNKNOWN : greekText(total[name], places)} tip={tip} />
      ))}
      <LotSwitch timesLot={timesLot} onTimesLot={onTimesLot} />
    </div>
  )
}
