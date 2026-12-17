import { useEffect, useMemo, useRef } from 'react'
import type { Chain, ChainStrike } from '../api/types/market'
import { formatRupees } from '../format/rupees'
import styles from '../styles/chain.module.css'
import { type ChainPick, SideCells, type TradeAsk } from './ChainCells'
import { ChainNotes } from './ChainNotes'
import { OFF_AXIS, atmOf } from './atm'
import { maxPain } from './maxPain'
import { strikeText } from '../format/strike'

export type { ChainPick, OptionSide, TradeAsk } from './ChainCells'

const CALL_HEADERS = ['OI', 'IV', 'Delta', 'Bid', 'Ask', 'LTP']
const PUT_HEADERS = ['LTP', 'Bid', 'Ask', 'Delta', 'IV', 'OI']
const FYERS_GREEKS: readonly string[] = ['IV', 'Delta']
const TRADE = 'Trade'
const STRIKE = 'Strike'
const PAISE_PER_RUPEE = 100

function headerText(name: string, fyers: boolean) {
  return fyers && FYERS_GREEKS.includes(name) ? `${name}, FYERS` : name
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

export function strikeShown(paise: number, fit: boolean) {
  return fit && paise % PAISE_PER_RUPEE === 0 ? `₹${strikeText(paise)}` : formatRupees(paise)
}

function StrikeRow({
  row,
  marks,
  spot,
  rateEntered,
  candles,
  fit,
  onPick,
  onTrade,
}: {
  row: ChainStrike
  marks: Marks
  spot: number | null
  rateEntered: boolean
  candles: boolean
  fit: boolean
  onPick?: (pick: ChainPick) => void
  onTrade?: (ask: TradeAsk) => void
}) {
  const strike = row.strike_paise
  const marked = [marks.atm && styles.atm, marks.pain && styles.maxPain].filter(Boolean).join(' ')
  return (
    <tr data-atm={marks.atm} data-max-pain={marks.pain} className={marked || undefined}>
      <SideCells row={row} side="CE" itm={spot !== null && strike < spot} rateEntered={rateEntered} candles={candles} onPick={onPick} onTrade={onTrade} />
      <th scope="row" className={styles.strike}>
        {strikeShown(strike, fit)}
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

function sidesOf(trading: boolean) {
  return {
    calls: trading ? [...CALL_HEADERS, TRADE] : CALL_HEADERS,
    puts: trading ? [TRADE, ...PUT_HEADERS] : PUT_HEADERS,
  }
}

function FitColumns({ trading }: { trading: boolean }) {
  const { calls, puts } = sidesOf(trading)
  return (
    <colgroup>
      {[...calls, STRIKE, ...puts].map((name, at) => (
        <col key={at} data-col={name.toLowerCase()} />
      ))}
    </colgroup>
  )
}

function ChainHead({ fyers, trading }: { fyers: boolean; trading: boolean }) {
  const { calls, puts } = sidesOf(trading)
  return (
    <thead>
      <tr className={styles.sides}>
        <th colSpan={calls.length} scope="colgroup" data-side="CE">
          Calls (CE)
        </th>
        <th rowSpan={2} scope="col" className={styles.strikeHead}>
          {STRIKE}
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
  fit = false,
  onPick,
  onTrade,
}: {
  chain: Chain
  tall?: boolean
  fit?: boolean
  onPick?: (pick: ChainPick) => void
  onTrade?: (ask: TradeAsk) => void
}) {
  const { strike: atm, why } = atmOf(chain)
  const pain = useMemo(() => maxPain(chain), [chain])
  const fyers = chain.greeks_source === 'fyers'
  const rateEntered = chain.risk_free_rate_ppb !== null || fyers
  const scroller = useAtmInTheMiddle(atm)
  return (
    <div className={styles.chain} data-fit={fit}>
      <ChainNotes spot={chain.spot_paise} pain={pain} offAxis={why === OFF_AXIS} />
      <div ref={scroller} className={styles.scroller} data-tall={tall} data-fit={fit}>
        <table aria-label="Option chain" className={styles.table} data-fit={fit}>
          {fit && <FitColumns trading={onTrade !== undefined} />}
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
                fit={fit}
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
