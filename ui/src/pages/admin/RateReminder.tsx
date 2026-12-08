import { Link } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import { counted } from '../../format/counts'
import { importFailedText } from './RateImport'
const DAY_MS = 86_400_000
function daysAgo(ts: number, now: number) {
  return `${counted(Math.floor((now - ts) / DAY_MS), 'days')} ago`
}
export function reminderText(lastEnteredTs: number | null, lastFetchedTs: number | null, now: number) {
  const entered =
    lastEnteredTs === null
      ? 'Enter the repo rate: none is entered yet'
      : `Update the repo rate: last entered ${daysAgo(lastEnteredTs, now)}`
  return lastFetchedTs === null ? entered : `${entered}; RBI's figures last fetched ${daysAgo(lastFetchedTs, now)}`
}
export function RateReminder() {
  const me = useMe()
  const reminder = me.data?.reminders.find((each) => each.kind === 'risk_free_rate_stale')
  if (!reminder) {
    return null
  }
  return (
    <p role="status">
      <span>{reminderText(reminder.last_entered_ts, reminder.last_fetched_ts, Date.now())}</span>{' '}
      <Link to="/admin/rates">Open the repo rate</Link>
    </p>
  )
}
export function RateImportReminder() {
  const me = useMe()
  const failed = me.data?.reminders.find((each) => each.kind === 'rate_import_failed')
  if (!failed) {
    return null
  }
  return (
    <p role="alert">
      The rate import {importFailedText(failed.failed_ts, failed.error)} <Link to="/admin/rates">Open the repo rate</Link>
    </p>
  )
}
