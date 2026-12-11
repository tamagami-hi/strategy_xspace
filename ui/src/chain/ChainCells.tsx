import type { ChainSide, ChainStrike } from '../api/types/market'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/chain.module.css'
import { causeOf } from './greeksUnknown'
import { type TradeAction, TradeButtons } from './TradeButtons'
import { strikeText } from '../format/strike'

export type OptionSide = 'CE' | 'PE'

export interface TradeAsk {
  strikePaise: number
  side: OptionSide
  action: TradeAction
  lots: number
}

export interface ChainPick {
  strikePaise: number
  side: OptionSide
  cell: ChainSide
}

const NO_RATE = 'no rate entered'
const NOT_IN_CANDLES = 'not in candles'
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

interface Shade {
  'data-side': OptionSide
  'data-itm': boolean
}

function GreekCells({
  side,
  cell,
  rateEntered,
  shade,
}: {
  side: OptionSide
  cell: ChainSide | null
  rateEntered: boolean
  shade: Shade
}) {
  const cause = causeOf(cell)
  if (cell && cause && cell.iv === null && cell.delta === null) {
    return (
      <td {...shade} colSpan={2} className={styles.unknownGreeks} title={`IV and delta unknown: ${cause.full}`}>
        {`unknown: ${cause.short}`}
      </td>
    )
  }
  const iv = <td {...shade}>{greek(cell?.iv, rateEntered, (value) => `${(value * 100).toFixed(2)}%`)}</td>
  const delta = <td {...shade}>{greek(cell?.delta, rateEntered, (value) => value.toFixed(2))}</td>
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
  shade,
  onPick,
}: {
  row: ChainStrike
  side: OptionSide
  cell: ChainSide | null
  shade: Shade
  onPick?: (pick: ChainPick) => void
}) {
  const price = money(cell?.ltp_paise)
  if (!cell || !onPick) {
    return <td {...shade}>{price}</td>
  }
  const name = `${side} ${formatRupees(row.strike_paise)} LTP ${price}`
  return (
    <td {...shade}>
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
  itm,
  rateEntered,
  candles = false,
  onPick,
  onTrade,
}: {
  row: ChainStrike
  side: OptionSide
  itm: boolean
  rateEntered: boolean
  candles?: boolean
  onPick?: (pick: ChainPick) => void
  onTrade?: (ask: TradeAsk) => void
}) {
  const cell = side === 'CE' ? row.ce : row.pe
  const shade: Shade = { 'data-side': side, 'data-itm': itm }
  const oi = <td {...shade}>{cell ? known(cell.oi, CONTRACTS.format) : ''}</td>
  const greeks = <GreekCells side={side} cell={cell} rateEntered={rateEntered} shade={shade} />
  const book = (
    <>
      <td {...shade}>{candles ? NOT_IN_CANDLES : money(cell?.bid_paise)}</td>
      <td {...shade}>{candles ? NOT_IN_CANDLES : money(cell?.ask_paise)}</td>
    </>
  )
  const price = <PriceCell row={row} side={side} cell={cell} shade={shade} onPick={onPick} />
  const strikePaise = row.strike_paise
  const trade = onTrade && (
    <td {...shade}>
      {cell && (
        <TradeButtons name={`${strikeText(strikePaise)} ${side}`} onTrade={(action, lots) => onTrade({ strikePaise, side, action, lots })} />
      )}
    </td>
  )
  return side === 'CE' ? (
    <>
      {oi}
      {greeks}
      {book}
      {price}
      {trade}
    </>
  ) : (
    <>
      {trade}
      {price}
      {book}
      {greeks}
      {oi}
    </>
  )
}
