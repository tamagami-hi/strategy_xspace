import styles from '../styles/chain.module.css'

export const COMPUTED = "computed: Black-76 on the candle's close at the repo rate, as FYERS gave none"

export function ComputedMark() {
  return (
    <abbr className={styles.computed} title={COMPUTED}>
      c
    </abbr>
  )
}
