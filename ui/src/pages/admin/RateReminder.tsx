import { Link } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import { counted } from '../../format/counts'
const DAY_MS = 86_400_000
export function reminderText(lastEnteredTs: number | null, now: number) {
  if (lastEnteredTs === null) {
    return 'Enter the repo rate: none is entered yet'
  }
  const days = Math.floor((now - lastEnteredTs) / DAY_MS)
  return `Update the repo rate: last entered ${counted(days, 'days')} ago`
}
export function RateReminder() {
  const me = useMe()
  const reminder = me.data?.reminders.find((each) => each.kind === 'risk_free_rate_stale')
  if (!reminder) {
    return null
  }
  return (
    <p role="status">
      <span>{reminderText(reminder.last_entered_ts, Date.now())}</span>{' '}
      <Link to="/admin/rates">Open the repo rate</Link>
    </p>
  )
}
