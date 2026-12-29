import { formatRupees } from '../../format/rupees'
import styles from '../../styles/whatIfWhy.module.css'
import { premiumText } from '../lines/figureText'
import { type Side, optionName } from './chainWords'
import type { Way } from './useMoves'

export interface Pressing {
  shown: readonly string[]
  onChart: (contract: string) => void
}

export function PriceButton({ strike, side, paise, moved, shown, onChart }: { strike: number; side: Side; paise: number; moved?: Way } & Pressing) {
  const contract = `${side}:${strike}`
  const hasChart = shown.includes(contract)
  const name = `${optionName(strike, side)}, ${formatRupees(paise)}`
  return (
    <button
      type="button"
      className={styles.price}
      data-charted={hasChart}
      data-moved={moved}
      aria-label={hasChart ? `${name}, has a chart` : `Chart of ${name}`}
      onClick={() => onChart(contract)}
    >
      {premiumText(paise)}
    </button>
  )
}
