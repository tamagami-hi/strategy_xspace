import { useEffect, useRef } from 'react'
import type { Chain, ChainStrike } from '../api/types/market'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/chain.module.css'
import { type ChainPick, SideCells, money } from './ChainCells'
import { unknownCauses } from './greeksUnknown'

export type { ChainPick, OptionSide } from './ChainCells'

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
  return (
    <tr data-atm={atm} className={atm ? styles.atm : undefined}>
      <SideCells row={row} side="CE" rateEntered={rateEntered} onPick={onPick} />
      <th scope="row" className={styles.strike}>
        {formatRupees(row.strike_paise)}
      </th>
      <SideCells row={row} side="PE" rateEntered={rateEntered} onPick={onPick} />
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
  const causes = unknownCauses(chain)
  return (
    <div className={styles.chain}>
      <p className={styles.note}>
        Forward {money(chain.forward_paise)}, spot {money(chain.spot_paise)}, expiry {known(chain.expiry, String)}
      </p>
      {causes && <p className={styles.note}>{causes}</p>}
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
