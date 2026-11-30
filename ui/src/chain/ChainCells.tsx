import type { ChainSide, ChainStrike } from '../api/types/market'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/chain.module.css'
import { causeOf } from './greeksUnknown'

export type OptionSide = 'CE' | 'PE'

export interface ChainPick {
  strikePaise: number
  side: OptionSide
  cell: ChainSide
}

const NO_RATE = 'no rate entered'
const CONTRACTS = new Intl.NumberFormat('en-IN')

export function money(paise: number | null | undefined) {
  return paise === undefined ? '' : known(paise, formatRupees)
}

function greek(value: number | null | undefined, rateEntered: boolean, text: (value: number) => string) {
  if (value === undefined) {
    return ''
  }
  if (value === null && !rateEntered) {
    return NO_RATE
  }
  return known(value, text)
}

function GreekCells({ side, cell, rateEntered }: { side: OptionSide; cell: ChainSide | null; rateEntered: boolean }) {
  const cause = causeOf(cell)
  if (cell && cause && cell.iv === null && cell.delta === null) {
    return (
      <td colSpan={2} className={styles.unknownGreeks} title={`IV and delta unknown: ${cause.full}`}>
        {`unknown: ${cause.short}`}
      </td>
    )
  }
  const iv = <td>{greek(cell?.iv, rateEntered, (value) => `${(value * 100).toFixed(2)}%`)}</td>
  const delta = <td>{greek(cell?.delta, rateEntered, (value) => value.toFixed(2))}</td>
  return side === 'CE' ? (
    <>
      {iv}
      {delta}
    </>
  ) : (
    <>
      {delta}
      {iv}
    </>
  )
}

function PriceCell({
  row,
  side,
  cell,
  onPick,
}: {
  row: ChainStrike
  side: OptionSide
  cell: ChainSide | null
  onPick?: (pick: ChainPick) => void
}) {
  const price = money(cell?.ltp_paise)
  if (!cell || !onPick) {
    return <td>{price}</td>
  }
  const name = `${side} ${formatRupees(row.strike_paise)} LTP ${price}`
  return (
    <td>
      <button
        type="button"
        aria-label={name}
        className={styles.pick}
        onClick={() => onPick({ strikePaise: row.strike_paise, side, cell })}
      >
        {price}
      </button>
    </td>
  )
}

export function SideCells({
  row,
  side,
  rateEntered,
  onPick,
}: {
  row: ChainStrike
  side: OptionSide
  rateEntered: boolean
  onPick?: (pick: ChainPick) => void
}) {
  const cell = side === 'CE' ? row.ce : row.pe
  const oi = <td>{cell ? known(cell.oi, CONTRACTS.format) : ''}</td>
  const greeks = <GreekCells side={side} cell={cell} rateEntered={rateEntered} />
  const book = (
    <>
      <td>{money(cell?.bid_paise)}</td>
      <td>{money(cell?.ask_paise)}</td>
    </>
  )
  const price = <PriceCell row={row} side={side} cell={cell} onPick={onPick} />
  return side === 'CE' ? (
    <>
      {oi}
      {greeks}
      {book}
      {price}
    </>
  ) : (
    <>
      {price}
      {book}
      {greeks}
      {oi}
    </>
  )
}
