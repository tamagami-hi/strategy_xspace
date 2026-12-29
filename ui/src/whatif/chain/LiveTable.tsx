import type { LiveChain, LiveQuote, LiveStrike } from '../../api/types/live'
import { strikeText } from '../../format/strike'
import styles from '../../styles/whatIfWhy.module.css'
import { PriceButton, type Pressing } from './PriceButton'
import type { Side } from './chainWords'
import { LIVE_CHAIN, heardText, lackText } from './liveWords'
import { type Way, useMoves } from './useMoves'

interface Beside extends Pressing {
  ts: number | null
  moves: ReadonlyMap<string, Way>
}

function QuoteCell({ strike, side, quote, ts, moves, ...pressing }: { strike: number; side: Side; quote: LiveQuote | null } & Beside) {
  if (quote === null) {
    return (
      <td>
        <small>not listed</small>
      </td>
    )
  }
  const { price_paise: paise } = quote
  const said = paise === null ? lackText(quote) : heardText(quote, ts)
  return (
    <td>
      {paise !== null && <PriceButton strike={strike} side={side} paise={paise} moved={moves.get(`${side}:${strike}`)} {...pressing} />}
      {said !== null && <small>{said}</small>}
    </td>
  )
}

export function LiveTable({ chain, rows, ...pressing }: { chain: LiveChain; rows: readonly LiveStrike[] } & Pressing) {
  const beside = { ts: chain.ts, moves: useMoves(chain), ...pressing }
  return (
    <table className={styles.chain} aria-label={LIVE_CHAIN}>
      <thead>
        <tr>
          <th scope="col">Call</th>
          <th scope="col">Strike</th>
          <th scope="col">Put</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(({ strike_paise: strike, ce, pe }) => {
          const isAtm = strike === chain.at_the_money_paise
          return (
            <tr key={strike} data-atm={isAtm}>
              <QuoteCell strike={strike} side="ce" quote={ce} {...beside} />
              <th scope="row">
                {strikeText(strike)}
                {isAtm && <small>ATM</small>}
              </th>
              <QuoteCell strike={strike} side="pe" quote={pe} {...beside} />
            </tr>
          )
        })}
      </tbody>
    </table>
  )
}
