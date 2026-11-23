import { useMarketStatus } from '../../api/queries/session'
import type { MarketStatus } from '../../api/types'
import { istTime } from '../../format/time'

export function bannerText(status: MarketStatus) {
  if (!status.session_open) {
    return null
  }
  if (!status.work_held) {
    const until = status.closes_ts === null ? '' : ` until ${istTime(status.closes_ts)}`
    return `The market is open${until}. Backtests run through the session`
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
  return <p role="status">{text}</p>
}
