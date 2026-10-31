import { useMarketStatus } from '../../api/queries/session'
import type { MarketStatus } from '../../api/types'
import { istTime } from '../../format/time'
import styles from '../../styles/shell.module.css'

export function bannerText(status: MarketStatus) {
  if (!status.session_open) {
    return null
  }
  const close = status.closes_ts === null ? '' : `, ${istTime(status.closes_ts)}`
  const held = status.holidays_entered ? '' : '. No exchange holiday is entered, so every weekday is held'
  return `Backtesting resumes at the close${close}${held}`
}

export function MarketBanner() {
  const status = useMarketStatus(true)
  const text = status.data ? bannerText(status.data) : null
  if (!text) {
    return null
  }
  return (
    <p role="status" className={styles.banner}>
      {text}
    </p>
  )
}
