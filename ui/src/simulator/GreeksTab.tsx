import type { BookLeg } from '../api/types/book'
import type { Greeks, Payoff, PayoffLeg } from '../api/types/payoff'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/simulator.module.css'
import { bookName, sideWord } from './bookNames'
import { LotSwitch } from './GreeksFigures'
import { GREEKS, causesText, greekText, legGreeks, totalGreeks } from './greeks'

const PERCENT = 100
const NO_IV = 'none: a future'

function ivText(leg: PayoffLeg) {
  if (leg.iv !== null) {
    return `${(leg.iv * PERCENT).toFixed(2)}%`
  }
  return leg.kind === 'FUT' ? NO_IV : UNKNOWN
}

function Cells({ greeks, unknown }: { greeks: Greeks | null; unknown: string }) {
  if (greeks === null) {
    return (
      <td colSpan={GREEKS.length} data-text className={styles.muted}>
        {UNKNOWN}: {unknown}
      </td>
    )
  }
  return GREEKS.map(([name, , places]) => <td key={name}>{greekText(greeks[name], places)}</td>)
}

interface GreeksTabProps {
  underlying: string
  payoff: Payoff
  book: readonly BookLeg[]
  timesLot: boolean
  onTimesLot: (timesLot: boolean) => void
}

export function GreeksTab({ underlying, payoff, book, timesLot, onTimesLot }: GreeksTabProps) {
  const total = totalGreeks(payoff, book, timesLot)
  return (
    <div className={styles.tab}>
      <LotSwitch timesLot={timesLot} onTimesLot={onTimesLot} />
      <div className={styles.legsBox}>
        <table aria-label="Greeks by leg" className={styles.legs}>
          <thead>
            <tr>
              <th scope="col">Leg</th>
              <th scope="col">IV</th>
              {GREEKS.map(([name, label]) => (
                <th key={name} scope="col">
                  {label}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {payoff.legs.map((leg) => (
              <tr key={leg.leg}>
                <th scope="row" data-text>
                  {sideWord(leg.side)} {bookName(underlying, leg)}
                </th>
                <td>{ivText(leg)}</td>
                <Cells greeks={legGreeks(leg, book, timesLot)} unknown={leg.unknown?.words ?? causesText([])} />
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row" data-text>
                Total
              </th>
              <td />
              <Cells greeks={total} unknown={causesText(payoff.greeks_unknown)} />
            </tr>
          </tfoot>
        </table>
      </div>
    </div>
  )
}
