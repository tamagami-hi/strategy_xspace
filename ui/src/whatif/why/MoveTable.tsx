import type { Missing, ReadingAnswer, WhatIfPaise } from '../../api/types/whatif'
import { formatRupees } from '../../format/rupees'
import { istTime } from '../../format/time'
import styles from '../../styles/whatIfWhy.module.css'
import { BEYOND, BEYOND_MARK } from '../chain/chainWords'
import { premiumText } from '../lines/figureText'
import { whyMissing } from '../reasonWords'

type Table = NonNullable<ReadingAnswer['table']>

const WHOLE_FROM_PAISE = 100_000
const PAISE_PER_RUPEE = 100
const WHOLE = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 0 })

function priceText(paise: WhatIfPaise) {
  return paise !== null && paise >= WHOLE_FROM_PAISE ? WHOLE.format(paise / PAISE_PER_RUPEE) : premiumText(paise)
}

function moveText(percent: number) {
  const sign = percent < 0 ? '−' : '+'
  return `${percent === 0 ? '' : sign}${Math.abs(percent)}%`
}

function Cell({ paise, isNow, isBeyond }: { paise: WhatIfPaise; isNow: boolean; isBeyond: boolean }) {
  return (
    <td data-now={isNow} title={paise === null ? undefined : formatRupees(paise)} className={paise === null ? styles.unknown : undefined}>
      {priceText(paise)}
      {isBeyond && <sup>{BEYOND_MARK}</sup>}
    </td>
  )
}

function Rows({ table: { index_percent: moves, volatility_times: times, paise, beyond_traded_strikes: beyond } }: { table: Table }) {
  return moves.map((move, column) => (
    <tr key={move}>
      <th scope="row">{moveText(move)}</th>
      {times.map((each, row) => (
        <Cell key={each} paise={paise[row]?.[column] ?? null} isNow={move === 0 && each === 1} isBeyond={beyond?.[row]?.[column] === true} />
      ))}
    </tr>
  ))
}

export function MoveTable({ table, ts, missing }: { table: Table; ts: number; missing: Missing }) {
  const { volatility_times: times, paise, beyond_traded_strikes: beyond } = table
  const hasUnknown = paise.some((row) => row.includes(null))
  const hasBeyond = beyond?.some((row) => row.includes(true)) ?? false
  return (
    <>
      <p className={styles.small}>
        {`Its price at ${istTime(ts)} if the index stood so much lower or higher (down the side) and volatility were so many times what it is there (across). From ₹1,000 on to the whole rupee.`}
      </p>
      <table className={styles.moves} aria-label="Its price by the move of the index and of volatility">
        <thead>
          <tr>
            <th scope="col">Index</th>
            {times.map((each) => (
              <th key={each} scope="col">{`${each}×`}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          <Rows table={table} />
        </tbody>
      </table>
      {hasBeyond && <p className={styles.small}>{BEYOND}</p>}
      {hasUnknown && <p className={styles.small}>{`Not known where it says so: ${whyMissing(missing, 'table.paise')}.`}</p>}
    </>
  )
}
