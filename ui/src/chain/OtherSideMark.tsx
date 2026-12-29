import styles from '../styles/chain.module.css'
import type { OptionSide } from './ChainCells'

const OTHER = {
  CE: { short: 'pe', title: "The call's close gives no volatility of its own, so this is the put's at the same strike." },
  PE: { short: 'ce', title: "The put's close gives no volatility of its own, so this is the call's at the same strike." },
} as const satisfies Record<OptionSide, { short: string; title: string }>

export function OtherSideMark({ side }: { side: OptionSide }) {
  const { short, title } = OTHER[side]
  return (
    <abbr className={styles.otherSide} title={title}>
      {short}
    </abbr>
  )
}
