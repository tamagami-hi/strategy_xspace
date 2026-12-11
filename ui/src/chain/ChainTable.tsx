import { useEffect, useMemo, useRef } from 'react'
import type { Chain, ChainStrike } from '../api/types/market'
import { formatRupees } from '../format/rupees'
import styles from '../styles/chain.module.css'
import { type ChainPick, SideCells, type TradeAsk } from './ChainCells'
import { ChainNotes } from './ChainNotes'
import { maxPain } from './maxPain'

export type { ChainPick, OptionSide, TradeAsk } from './ChainCells'

const CALL_HEADERS = ['OI', 'IV', 'Delta', 'Bid', 'Ask', 'LTP']
const PUT_HEADERS = ['LTP', 'Bid', 'Ask', 'Delta', 'IV', 'OI']
const FYERS_GREEKS: readonly string[] = ['IV', 'Delta']
const TRADE = 'Trade'

function headerText(name: string, fyers: boolean) {
  return fyers && FYERS_GREEKS.includes(name) ? `${name}, FYERS` : name
}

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

interface Marks {
  atm: boolean
  pain: boolean
}

function StrikeMarks({ atm, pain }: Marks) {
  return (
    <>
      {atm && ' '}
      {atm && <span className={`${styles.badge} ${styles.atmBadge}`}>ATM</span>}
      {pain && ' '}
      {pain && <span className={`${styles.badge} ${styles.painBadge}`}>Max pain</span>}
    </>
  )
}

function StrikeRow({
  row,
  marks,
  spot,
  rateEntered,
  candles,
  onPick,
  onTrade,
}: {
  row: ChainStrike
  marks: Marks
  spot: number | null
  rateEntered: boolean
  candles: boolean
  onPick?: (pick: ChainPick) => void
  onTrade?: (ask: TradeAsk) => void
}) {
  const strike = row.strike_paise
  const marked = [marks.atm && styles.atm, marks.pain && styles.maxPain].filter(Boolean).join(' ')
  return (
    <tr data-atm={marks.atm} data-max-pain={marks.pain} className={marked || undefined}>
      <SideCells row={row} side="CE" itm={spot !== null && strike < spot} rateEntered={rateEntered} candles={candles} onPick={onPick} onTrade={onTrade} />
      <th scope="row" className={styles.strike}>
        {formatRupees(strike)}
        <StrikeMarks {...marks} />
      </th>
      <SideCells row={row} side="PE" itm={spot !== null && strike > spot} rateEntered={rateEntered} candles={candles} onPick={onPick} onTrade={onTrade} />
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

function ChainHead({ fyers, trading }: { fyers: boolean; trading: boolean }) {
  const calls = trading ? [...CALL_HEADERS, TRADE] : CALL_HEADERS
  const puts = trading ? [TRADE, ...PUT_HEADERS] : PUT_HEADERS
  return (
    <thead>
      <tr className={styles.sides}>
        <th colSpan={calls.length} scope="colgroup" data-side="CE">
          Calls (CE)
        </th>
        <th rowSpan={2} scope="col" className={styles.strikeHead}>
          Strike
        </th>
        <th colSpan={puts.length} scope="colgroup" data-side="PE">
          Puts (PE)
        </th>
      </tr>
      <tr>
        {calls.map((name) => (
          <th key={`ce-${name}`} scope="col" data-side="CE">
            {headerText(name, fyers)}
          </th>
        ))}
        {puts.map((name) => (
          <th key={`pe-${name}`} scope="col" data-side="PE">
            {headerText(name, fyers)}
          </th>
        ))}
      </tr>
    </thead>
  )
}

export function ChainTable({
  chain,
  tall = false,
  onPick,
  onTrade,
}: {
  chain: Chain
  tall?: boolean
  onPick?: (pick: ChainPick) => void
  onTrade?: (ask: TradeAsk) => void
}) {
  const atm = atmStrike(chain)
  const pain = useMemo(() => maxPain(chain), [chain])
  const fyers = chain.greeks_source === 'fyers'
  const rateEntered = chain.risk_free_rate_ppb !== null || fyers
  const scroller = useAtmInTheMiddle(atm)
  return (
    <div className={styles.chain}>
      <ChainNotes spot={chain.spot_paise} pain={pain} />
      <div ref={scroller} className={styles.scroller} data-tall={tall}>
        <table aria-label="Option chain" className={styles.table}>
          <ChainHead fyers={fyers} trading={onTrade !== undefined} />
          <tbody>
            {chain.strikes.map((row) => (
              <StrikeRow
                key={row.strike_paise}
                row={row}
                marks={{ atm: row.strike_paise === atm, pain: row.strike_paise === pain.strikePaise }}
                spot={chain.spot_paise}
                rateEntered={rateEntered}
                candles={chain.source === 'candles'}
                onPick={onPick}
                onTrade={onTrade}
              />
            ))}
          </tbody>
        </table>
      </div>
    </div>
  )
}
