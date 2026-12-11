import type { ManualBook } from '../api/types/book'
import { istSeconds } from '../format/time'
import styles from '../styles/simulator.module.css'
import { activityOf } from './activity'

export function ActivityTab({ book, underlying }: { book: ManualBook | null; underlying: string }) {
  const happened = activityOf(book, underlying)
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
