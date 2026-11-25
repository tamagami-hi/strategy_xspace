import { useEffect, useRef } from 'react'
import type { Chain, ChainSide, ChainStrike } from '../api/types/market'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/chain.module.css'

export type OptionSide = 'CE' | 'PE'

export interface ChainPick {
  strikePaise: number
  side: OptionSide
  cell: ChainSide
}

const NO_RATE = 'no rate entered'
const CONTRACTS = new Intl.NumberFormat('en-IN')
const CALL_HEADERS = ['OI', 'IV', 'Delta', 'Bid', 'Ask', 'LTP']
const PUT_HEADERS = ['LTP', 'Bid', 'Ask', 'Delta', 'IV', 'OI']

export function atmStrike(chain: Chain) {
  const { spot_paise: spot, strikes } = chain
  if (spot === null || strikes.length === 0) {
    return null
  }
  const nearer = (best: number, strike: number) => {
    const gap = Math.abs(strike - spot) - Math.abs(best - spot)
    return gap < 0 || (gap === 0 && strike < best) ? strike : best
  }
  return strikes.map((row) => row.strike_paise).reduce(nearer)
}

function money(paise: number | null | undefined) {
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

function sideCells(cell: ChainSide | null, rateEntered: boolean) {
  return {
    OI: cell ? known(cell.oi, CONTRACTS.format) : '',
    IV: greek(cell?.iv, rateEntered, (iv) => `${(iv * 100).toFixed(2)}%`),
    Delta: greek(cell?.delta, rateEntered, (delta) => delta.toFixed(2)),
    Bid: money(cell?.bid_paise),
    Ask: money(cell?.ask_paise),
  }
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

function StrikeRow({
  row,
  atm,
  rateEntered,
  onPick,
}: {
  row: ChainStrike
  atm: boolean
  rateEntered: boolean
  onPick?: (pick: ChainPick) => void
}) {
  const call = sideCells(row.ce, rateEntered)
  const put = sideCells(row.pe, rateEntered)
  return (
    <tr data-atm={atm} className={atm ? styles.atm : undefined}>
      <td>{call.OI}</td>
      <td>{call.IV}</td>
      <td>{call.Delta}</td>
      <td>{call.Bid}</td>
      <td>{call.Ask}</td>
      <PriceCell row={row} side="CE" cell={row.ce} onPick={onPick} />
      <th scope="row" className={styles.strike}>
        {formatRupees(row.strike_paise)}
      </th>
      <PriceCell row={row} side="PE" cell={row.pe} onPick={onPick} />
      <td>{put.Bid}</td>
      <td>{put.Ask}</td>
      <td>{put.Delta}</td>
      <td>{put.IV}</td>
      <td>{put.OI}</td>
    </tr>
  )
}

function useAtmInTheMiddle(atm: number | null) {
  const scroller = useRef<HTMLDivElement>(null)
  const known = atm !== null
  useEffect(() => {
    const box = scroller.current
    const row = box?.querySelector<HTMLElement>('[data-atm="true"]')
    if (box && row) {
      box.scrollTop = row.offsetTop - (box.clientHeight - row.offsetHeight) / 2
    }
  }, [known])
  return scroller
}

export function ChainTable({
  chain,
  tall = false,
  onPick,
}: {
  chain: Chain
  tall?: boolean
  onPick?: (pick: ChainPick) => void
}) {
  const atm = atmStrike(chain)
  const rateEntered = chain.risk_free_rate_ppb !== null
  const scroller = useAtmInTheMiddle(atm)
  return (
    <div className={styles.chain}>
      <p className={styles.note}>
        Forward {money(chain.forward_paise)}, spot {money(chain.spot_paise)}, expiry {known(chain.expiry, String)}
      </p>
      <div ref={scroller} className={styles.scroller} data-tall={tall}>
        <table aria-label="Option chain" className={styles.table}>
          <thead>
            <tr>
              {CALL_HEADERS.map((name) => (
                <th key={`ce-${name}`}>{name}</th>
              ))}
              <th>Strike</th>
              {PUT_HEADERS.map((name) => (
                <th key={`pe-${name}`}>{name}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {chain.strikes.map((row) => (
              <StrikeRow
                key={row.strike_paise}
                row={row}
                atm={row.strike_paise === atm}
                rateEntered={rateEntered}
                onPick={onPick}
              />
            ))}
          </tbody>
        </table>
      </div>
    </div>
  )
}
