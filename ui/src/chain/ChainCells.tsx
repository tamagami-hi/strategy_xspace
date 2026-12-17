import type { ChainSide, ChainStrike } from '../api/types/market'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/chain.module.css'
import { ComputedMark } from './ComputedMark'
import { causeOf } from './greeksUnknown'
import { TradeButtons, type TradeToggles } from './TradeButtons'
import { strikeText } from '../format/strike'

export type OptionSide = 'CE' | 'PE'

export type TradesOf = (strikePaise: number, side: OptionSide) => TradeToggles

export interface ChainPick {
  strikePaise: number
  side: OptionSide
  cell: ChainSide
}

const NO_RATE = 'no rate entered'
const NO_BOOK_IN_CANDLES = 'candles hold no bid or ask'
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

function GreekCell({ shade, computed, text }: { shade: Shade; computed: boolean; text: string }) {
  return (
    <td {...shade} data-computed={computed || undefined}>
      {text}
      {computed && <ComputedMark />}
    </td>
  )
}

function GreekCells({
  side,
  cell,
  rateEntered,
  candles,
  shade,
}: {
  side: OptionSide
  cell: ChainSide | null
  rateEntered: boolean
  candles: boolean
  shade: Shade
}) {
  const cause = causeOf(cell, candles)
  if (cell && cause && cell.iv === null && cell.delta === null) {
    return (
      <td {...shade} colSpan={2} className={styles.unknownGreeks} title={`IV and delta unknown: ${cause.full}`}>
        {`unknown: ${cause.short}`}
      </td>
    )
  }
  const ivText = greek(cell?.iv, rateEntered, (value) => `${(value * 100).toFixed(2)}%`)
  const deltaText = greek(cell?.delta, rateEntered, (value) => value.toFixed(2))
  const iv = <GreekCell shade={shade} computed={cell?.iv_computed === true} text={ivText} />
  const delta = <GreekCell shade={shade} computed={cell?.delta_computed === true} text={deltaText} />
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

function BookCell({ candles, paise, shade }: { candles: boolean; paise: number | null | undefined; shade: Shade }) {
  if (!candles || paise === undefined) {
    return <td {...shade}>{money(paise)}</td>
  }
  return (
    <td {...shade} title={NO_BOOK_IN_CANDLES} aria-label={NO_BOOK_IN_CANDLES}>
      —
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
  tradesOf,
}: {
  row: ChainStrike
  side: OptionSide
  itm: boolean
  rateEntered: boolean
  candles?: boolean
  onPick?: (pick: ChainPick) => void
  tradesOf?: TradesOf
}) {
  const cell = side === 'CE' ? row.ce : row.pe
  const shade: Shade = { 'data-side': side, 'data-itm': itm }
  const oi = <td {...shade}>{cell ? known(cell.oi, CONTRACTS.format) : ''}</td>
  const greeks = <GreekCells side={side} cell={cell} rateEntered={rateEntered} candles={candles} shade={shade} />
  const book = (
    <>
      <BookCell candles={candles} paise={cell?.bid_paise} shade={shade} />
      <BookCell candles={candles} paise={cell?.ask_paise} shade={shade} />
    </>
  )
  const price = <PriceCell row={row} side={side} cell={cell} shade={shade} onPick={onPick} />
  const strikePaise = row.strike_paise
  const trade = tradesOf && <td {...shade}>{cell && <TradeButtons name={`${strikeText(strikePaise)} ${side}`} {...tradesOf(strikePaise, side)} />}</td>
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
