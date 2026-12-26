import type { ChainAnswer, ChainPrice, WhatIfPaise } from '../../api/types/whatif'
import { formatRupees } from '../../format/rupees'
import { strikeText } from '../../format/strike'
import { known } from '../../format/unknown'
import styles from '../../styles/whatIfWhy.module.css'
import { premiumText } from '../lines/figureText'
import { BEYOND_MARK, type Side, type Strike, chainName, optionName } from './chainWords'

interface Pressing {
  shown: readonly string[]
  onChart: (contract: string) => void
}

const PERCENT = 100

function ivText(iv: number) {
  return `${(iv * PERCENT).toFixed(1)}%`
}

function PriceButton({ strike, side, paise, shown, onChart }: { strike: number; side: Side; paise: number } & Pressing) {
  const contract = `${side}:${strike}`
  const hasChart = shown.includes(contract)
  const name = `${optionName(strike, side)}, ${formatRupees(paise)}`
  return (
    <button
      type="button"
      className={styles.price}
      data-charted={hasChart}
      aria-label={hasChart ? `${name}, has a chart` : `Chart of ${name}`}
      onClick={() => onChart(contract)}
    >
      {premiumText(paise)}
    </button>
  )
}

function PriceCell({ row, side, isWide, ...pressing }: { row: Strike; side: Side; isWide: boolean } & Pressing) {
  const { price_paise: paise, at_the_start_paise: start, beyond_traded_strikes: isBeyond } = row[side]
  return (
    <td>
      {paise === null ? (
        <span className={styles.unknown}>{premiumText(null)}</span>
      ) : (
        <PriceButton strike={row.strike_paise} side={side} paise={paise} {...pressing} />
      )}
      {isBeyond && <sup>{BEYOND_MARK}</sup>}
      {!isWide && <small>{premiumText(start)}</small>}
    </td>
  )
}

function StartCell({ paise }: { paise: WhatIfPaise }) {
  return <td className={styles.soft}>{premiumText(paise)}</td>
}

function IvCell({ iv }: Pick<ChainPrice, 'iv'>) {
  return <td className={styles.soft}>{known(iv, ivText)}</td>
}

function Row({ row, isAtm, isWide, ...pressing }: { row: Strike; isAtm: boolean; isWide: boolean } & Pressing) {
  const { strike_paise: strike, ce, pe } = row
  return (
    <tr data-atm={isAtm}>
      {isWide && <IvCell iv={ce.iv} />}
      {isWide && <StartCell paise={ce.at_the_start_paise} />}
      <PriceCell row={row} side="ce" isWide={isWide} {...pressing} />
      <th scope="row">
        {strikeText(strike)}
        {isAtm && <small>ATM</small>}
      </th>
      <PriceCell row={row} side="pe" isWide={isWide} {...pressing} />
      {isWide && <StartCell paise={pe.at_the_start_paise} />}
      {isWide && <IvCell iv={pe.iv} />}
    </tr>
  )
}

function Head({ isWide }: { isWide: boolean }) {
  const across = isWide ? 3 : 1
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
          {['IV', 'At the start', 'Price', 'Price', 'At the start', 'IV'].map((name, at) => (
            <th key={at} scope="col">
              {name}
            </th>
          ))}
        </tr>
      )}
    </thead>
  )
}

export function PriceTable({ chain, rows, isWide, ...pressing }: { chain: ChainAnswer; rows: readonly Strike[]; isWide: boolean } & Pressing) {
  return (
    <table className={styles.chain} aria-label={chainName(chain.line)}>
      <Head isWide={isWide} />
      <tbody>
        {rows.map((row) => (
          <Row key={row.strike_paise} row={row} isAtm={row.strike_paise === chain.at_the_money_paise} isWide={isWide} {...pressing} />
        ))}
      </tbody>
    </table>
  )
}
