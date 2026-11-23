import { useMarketStatus } from '../../api/queries/session'
import type { MarketStatus } from '../../api/types'
import { istTime } from '../../format/time'
import styles from '../../styles/shell.module.css'

function titleOf(status: MarketStatus) {
  if (!status.session_open) {
    return 'The F&O session is closed'
  }
  return status.closes_ts === null ? 'The F&O session is open' : `The F&O session is open until ${istTime(status.closes_ts)}`
}

export function MarketChip() {
  const status = useMarketStatus(true).data
  return (
    <span className={styles.marketSlot}>
      {status && (
        <span className={styles.market} data-open={status.session_open || undefined} title={titleOf(status)}>
          {status.session_open ? 'Market open' : 'Market closed'}
        </span>
      )}
    </span>
  )
}
