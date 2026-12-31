import type { ChainAnswer, ChainPrice, WhatIfPaise } from '../../api/types/whatif'
import { counted } from '../../format/counts'
import { strikeText } from '../../format/strike'
import { UNKNOWN, known } from '../../format/unknown'
import styles from '../../styles/whatIfWhy.module.css'
import { ivText } from '../ivText'
import { premiumText } from '../lines/figureText'
import { PriceButton, type Pressing } from './PriceButton'
import { BEYOND_MARK, type Side, type Strike, chainName } from './chainWords'
import { tradedAt } from './spreadWords'

interface Shape {
  isWide: boolean
  hasSpread: boolean
  beside: string
}

function Spread({ price }: { price: ChainPrice }) {
  const traded = tradedAt(price)
  if (traded === null) {
    return <small>spread {UNKNOWN}</small>
  }
  const { buyer, seller } = traded
  return (
    <>
      <small>pays {premiumText(buyer)}</small>
      <small>gets {seller === null ? 'nothing' : premiumText(seller)}</small>
      <small>{counted(price.spread_days, 'days')}</small>
    </>
  )
}

function PriceCell({ row, side, isWide, hasSpread, beside, ...pressing }: { row: Strike; side: Side } & Shape & Pressing) {
  const { price_paise: paise, at_the_start_paise: start, beyond_traded_strikes: isBeyond } = row[side]
  return (
    <td>
      {paise === null ? (
        <span className={styles.unknown}>{premiumText(null)}</span>
      ) : (
        <PriceButton strike={row.strike_paise} side={side} paise={paise} {...pressing} />
      )}
      {isBeyond && <sup>{BEYOND_MARK}</sup>}
      {hasSpread && paise !== null && <Spread price={row[side]} />}
      {!isWide && <small>{hasSpread ? `${beside.replace('the ', '')} ${premiumText(start)}` : premiumText(start)}</small>}
    </td>
  )
}

function StartCell({ paise }: { paise: WhatIfPaise }) {
  return <td className={styles.soft}>{premiumText(paise)}</td>
}

function IvCell({ iv }: Pick<ChainPrice, 'iv'>) {
  return <td className={styles.soft}>{known(iv, ivText)}</td>
}

function Row({ row, isAtm, ...rest }: { row: Strike; isAtm: boolean } & Shape & Pressing) {
  const { strike_paise: strike, ce, pe } = row
  const { isWide } = rest
  return (
    <tr data-atm={isAtm}>
      {isWide && <IvCell iv={ce.iv} />}
      {isWide && <StartCell paise={ce.at_the_start_paise} />}
      <PriceCell row={row} side="ce" {...rest} />
      <th scope="row">
        {strikeText(strike)}
        {isAtm && <small>ATM</small>}
      </th>
      <PriceCell row={row} side="pe" {...rest} />
      {isWide && <StartCell paise={pe.at_the_start_paise} />}
      {isWide && <IvCell iv={pe.iv} />}
    </tr>
  )
}

function Head({ isWide, beside }: Pick<Shape, 'isWide' | 'beside'>) {
  const across = isWide ? 3 : 1
  const start = `At ${beside}`
  return (
    <thead>
      <tr>
        <th scope="colgroup" colSpan={across}>
          Call
        </th>
        <th scope="col" rowSpan={isWide ? 2 : 1}>
          Strike
        </th>
        <th scope="colgroup" colSpan={across}>
          Put
        </th>
      </tr>
      {isWide && (
        <tr>
          {['IV', start, 'Price', 'Price', start, 'IV'].map((name, at) => (
            <th key={at} scope="col">
              {name}
            </th>
          ))}
        </tr>
      )}
    </thead>
  )
}

export function PriceTable({ chain, rows, ...rest }: { chain: ChainAnswer; rows: readonly Strike[] } & Shape & Pressing) {
  return (
    <table className={styles.chain} aria-label={chainName(chain.line)}>
      <Head isWide={rest.isWide} beside={rest.beside} />
      <tbody>
        {rows.map((row) => (
          <Row key={row.strike_paise} row={row} isAtm={row.strike_paise === chain.at_the_money_paise} {...rest} />
        ))}
      </tbody>
    </table>
  )
}
