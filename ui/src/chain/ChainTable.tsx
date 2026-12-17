import { useEffect, useMemo, useRef } from 'react'
import type { Chain, ChainStrike } from '../api/types/market'
import { formatRupees } from '../format/rupees'
import styles from '../styles/chain.module.css'
import { type ChainPick, SideCells, type TradesOf } from './ChainCells'
import { ChainNotes } from './ChainNotes'
import { OFF_AXIS, atmOf } from './atm'
import { maxPain } from './maxPain'
import { strikeText } from '../format/strike'

export type { ChainPick, OptionSide, TradesOf } from './ChainCells'

const CALL_HEADERS = ['OI', 'IV', 'Delta', 'Bid', 'Ask', 'LTP']
const PUT_HEADERS = ['LTP', 'Bid', 'Ask', 'Delta', 'IV', 'OI']
const FYERS_GREEKS: readonly string[] = ['IV', 'Delta']
const SOURCE_WORDS: Record<NonNullable<Chain['greeks_source']>, string> = {
  fyers: 'FYERS',
  fyers_or_computed: 'FYERS or computed',
}
const TRADE = 'Trade'
const STRIKE = 'Strike'
const PAISE_PER_RUPEE = 100

type GreeksSource = Chain['greeks_source']

function headerText(name: string, source: GreeksSource) {
  return source && FYERS_GREEKS.includes(name) ? `${name}, ${SOURCE_WORDS[source]}` : name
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
  tradesOf,
}: {
  row: ChainStrike
  marks: Marks
  spot: number | null
  rateEntered: boolean
  candles: boolean
  fit: boolean
  onPick?: (pick: ChainPick) => void
  tradesOf?: TradesOf
}) {
  const strike = row.strike_paise
  const marked = [marks.atm && styles.atm, marks.pain && styles.maxPain].filter(Boolean).join(' ')
  return (
    <tr data-atm={marks.atm} data-max-pain={marks.pain} className={marked || undefined}>
      <SideCells row={row} side="CE" itm={spot !== null && strike < spot} rateEntered={rateEntered} candles={candles} onPick={onPick} tradesOf={tradesOf} />
      <th scope="row" className={styles.strike}>
        {strikeShown(strike, fit)}
        <StrikeMarks {...marks} />
      </th>
      <SideCells row={row} side="PE" itm={spot !== null && strike > spot} rateEntered={rateEntered} candles={candles} onPick={onPick} tradesOf={tradesOf} />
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

function ChainHead({ source, trading }: { source: GreeksSource; trading: boolean }) {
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
            {headerText(name, source)}
          </th>
        ))}
        {puts.map((name) => (
          <th key={`pe-${name}`} scope="col" data-side="PE">
            {headerText(name, source)}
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
  tradesOf,
}: {
  chain: Chain
  tall?: boolean
  fit?: boolean
  onPick?: (pick: ChainPick) => void
  tradesOf?: TradesOf
}) {
  const { strike: atm, why } = atmOf(chain)
  const pain = useMemo(() => maxPain(chain), [chain])
  const rateEntered = chain.risk_free_rate_ppb !== null || chain.greeks_source !== undefined
  const scroller = useAtmInTheMiddle(atm)
  return (
    <div className={styles.chain} data-fit={fit}>
      <ChainNotes spot={chain.spot_paise} pain={pain} offAxis={why === OFF_AXIS} />
      <div ref={scroller} className={styles.scroller} data-tall={tall} data-fit={fit}>
        <table aria-label="Option chain" className={styles.table} data-fit={fit}>
          {fit && <FitColumns trading={tradesOf !== undefined} />}
          <ChainHead source={chain.greeks_source} trading={tradesOf !== undefined} />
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
                tradesOf={tradesOf}
              />
            ))}
          </tbody>
        </table>
      </div>
    </div>
  )
}
