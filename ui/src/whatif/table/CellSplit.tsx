import type { TableAnswer, WorthRow } from '../../api/types/whatifTable'
import styles from '../../styles/whatIfTable.module.css'
import { aLot, levelText, madeOf, pointsText, rupeesText, signedText, whenText } from './tableWords'

const HALF = 50
const TIME = 'Time'

function lotText(changed: number, { lot_units: units, contract }: TableAnswer) {
  if (units === null) {
    return 'The size of a lot is not known for this day.'
  }
  const rupees = aLot(changed, units)
  const each = contract.startsWith('straddle') ? 'One lot of each' : 'One lot'
  return `${each}: buyer ${signedText(rupees, rupeesText)}, seller ${signedText(-rupees, rupeesText)}. Charges and spread are left out.`
}

export function CellSplit({ answer, row, at, underlying }: { answer: TableAnswer; row: WorthRow; at: number; underlying: string }) {
  const paise = row.paise[at] ?? null
  const { price_paise: price } = answer.now
  if (paise === null || price === null) {
    return null
  }
  const changed = paise - price
  const made = madeOf(answer, row, at)
  const parts = [
    [`${underlying}'s way`, row.index_paise[at] ?? 0],
    [TIME, row.time_paise[at] ?? 0],
    ['Volatility', row.volatility_paise[at] ?? 0],
  ] as const
  const most = Math.max(...parts.map(([, part]) => Math.abs(part)), 1)
  const against = changed === 0 ? 'the same as now' : `${pointsText(Math.abs(changed))} ${changed < 0 ? 'less' : 'more'} than now`
  return (
    <section className={styles.split} aria-label="The pressed cell">
      <strong>{`${underlying} at ${levelText(answer.levels_paise[at])} ${whenText(row)}: ${pointsText(paise)}, ${against}`}</strong>
      {made !== null && <p>{made}</p>}
      <dl>
        {parts.map(([name, part]) => (
          <div key={name}>
            <dt>{name}</dt>
            {name === TIME && row.minutes === 0 ? (
              <dd data-said>no time has passed</dd>
            ) : (
              <dd>
                <span className={styles.track} aria-hidden="true">
                  <span data-tone={part < 0 ? 'less' : 'more'} style={{ width: `${(HALF * Math.abs(part)) / most}%`, [part < 0 ? 'right' : 'left']: `${HALF}%` }} />
                </span>
                {signedText(part, pointsText)}
              </dd>
            )}
          </div>
        ))}
      </dl>
      <p>{lotText(changed, answer)}</p>
    </section>
  )
}
