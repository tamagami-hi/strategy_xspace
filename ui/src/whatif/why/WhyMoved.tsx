import type { Missing, WhatIfLineName, WhyMoved as Why } from '../../api/types/whatif'
import { known } from '../../format/unknown'
import styles from '../../styles/whatIfWhy.module.css'
import { type ForceRow, forceRows, movedText, signedRupees, sumOf } from './forces'

const HALF = 50
const MISSED = 'The parts read here do not add up to the price, so they are not shown.'
const WHOLE = 'The parts add up to it, and nothing is left over.'
const WHOLE_WITH_THE_REST = 'The parts add up to it with what the rule does not explain.'

function barStyle(paise: number, largest: number) {
  const long = largest === 0 ? 0 : Number(((Math.abs(paise) / largest) * HALF).toFixed(1))
  return { left: `${paise < 0 ? Number((HALF - long).toFixed(1)) : HALF}%`, width: `${long}%` }
}

function Row({ row: { key, name, paise, gamma, says }, largest }: { row: ForceRow; largest: number }) {
  return (
    <li>
      <h4>{name}</h4>
      <strong>{known(paise, signedRupees)}</strong>
      {paise !== null && (
        <span className={styles.track} aria-hidden="true">
          <span data-part="force" data-force={key} style={barStyle(paise, largest)} />
          {gamma !== null && <span data-part="gamma" style={barStyle(gamma, largest)} />}
        </span>
      )}
      {says !== null && <small>{says}</small>}
    </li>
  )
}

export function WhyMoved({ why, line, ts, missing }: { why: Why; line: WhatIfLineName; ts: number; missing: Missing }) {
  const rows = forceRows(why, line, missing)
  const sum = sumOf(rows, why)
  const largest = Math.max(...rows.flatMap(({ paise, gamma }) => [Math.abs(paise ?? 0), Math.abs(gamma ?? 0)]))
  return (
    <>
      <p>{movedText(why, line, ts)}</p>
      {sum === 'missed' ? (
        <p className={styles.held}>{MISSED}</p>
      ) : (
        <ul className={styles.forces}>
          {rows.map((row) => (
            <Row key={row.key} row={row} largest={largest} />
          ))}
        </ul>
      )}
      {sum === 'whole' && <p className={styles.small}>{line === 'real' ? WHOLE_WITH_THE_REST : WHOLE}</p>}
    </>
  )
}
