import type { DayRow } from '../api/types'
import { counted } from '../format/counts'
import { formatRupees } from '../format/rupees'
import styles from '../styles/results.module.css'

export const AT_LAST_TRADE = "with an exit priced at its contract's last price in the data"

function madeText(days: DayRow[]) {
  const nets = days.map((day) => day.net_pnl_paise)
  const whose = days.length === 1 ? ['That day makes', 'that day makes'] : ['Those days make', 'those days make']
  if (nets.includes(null)) {
    return `What ${whose[1]} is unknown.`
  }
  return `${whose[0]} ${formatRupees(nets.reduce<number>((sum, net) => sum + (net ?? 0), 0))} of the net profit.`
}

export function LastTrades({ days }: { days: DayRow[] | undefined }) {
  const priced = (days ?? []).filter((day) => day.kept && (day.last_trades ?? 0) > 0)
  if (priced.length === 0) {
    return null
  }
  return (
    <p role="note" aria-label="Days priced at a last price" className={styles.note}>
      On {counted(priced.length, 'days')} the data holds no later price for a contract whose exit was due, so that exit is
      priced at its last price of the day: {priced.map((day) => day.date).join(', ')}. {madeText(priced)}
    </p>
  )
}
