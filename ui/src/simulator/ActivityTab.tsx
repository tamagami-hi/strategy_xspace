import type { BookAlert, ManualBook } from '../api/types/book'
import { istSeconds } from '../format/time'
import styles from '../styles/simulator.module.css'
import { activityOf, refusedOf } from './activity'
import { firedText } from './alertWords'

interface ActivityTabProps {
  book: ManualBook | null
  alerts: readonly BookAlert[]
  underlying: string
}

function firedOf(alerts: readonly BookAlert[], underlying: string) {
  return alerts.flatMap((alert) =>
    alert.fired_ts === null ? [] : [{ key: `alert ${alert.id}`, ts: alert.fired_ts, side: undefined, text: firedText(alert, underlying) }],
  )
}

export function ActivityTab({ book, alerts, underlying }: ActivityTabProps) {
  const traded = activityOf(book, underlying)
  const happened = [...traded, ...refusedOf(book, underlying), ...firedOf(alerts, underlying)].toSorted((first, second) => first.ts - second.ts)
  return (
    <div className={styles.tab}>
      {happened.length === 0 ? (
        <p className={styles.note}>Nothing traded yet</p>
      ) : (
        <ol aria-label="Activity" className={styles.activity}>
          {happened.map(({ key, ts, side, text }) => (
            <li key={key} data-side={side}>
              <time dateTime={new Date(ts).toISOString()}>{istSeconds(ts)}</time>
              <span>{text}</span>
            </li>
          ))}
        </ol>
      )}
    </div>
  )
}
