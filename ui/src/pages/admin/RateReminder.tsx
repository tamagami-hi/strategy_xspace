import { useMe } from '../../api/queries/admin'
import { counted } from '../../format/counts'
import styles from '../../styles/admin.module.css'
const DAY_MS = 86_400_000
export function reminderText(lastEnteredTs: number | null, now: number) {
  if (lastEnteredTs === null) {
    return 'Enter the repo rate: none is entered yet'
  }
  const days = Math.floor((now - lastEnteredTs) / DAY_MS)
  return `Update the repo rate: last entered ${counted(days, 'days')} ago`
}
export function RateReminder({ now }: { now?: number }) {
  const me = useMe()
  const reminder = me.data?.reminders.find((each) => each.kind === 'risk_free_rate_stale')
  if (!reminder) {
    return null
  }
  return (
    <p role="status" className={styles.reminder}>
      {reminderText(reminder.last_entered_ts, now ?? Date.now())}
    </p>
  )
}
