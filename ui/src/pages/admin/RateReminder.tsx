import { Link } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import type { RateStale } from '../../api/types'
import { counted } from '../../format/counts'
import { rateOfPpb } from '../../format/numbers'
import { importFailedText } from './RateImport'
const DAY_MS = 86_400_000
function daysAgo(ts: number, now: number) {
  return `${counted(Math.floor((now - ts) / DAY_MS), 'days')} ago`
}
export function reminderText({ in_force: held, last_entered_ts: enteredTs, last_fetched_ts: fetchedTs }: RateStale, now: number) {
  const fetched = fetchedTs === null ? null : `RBI's figures were last fetched ${daysAgo(fetchedTs, now)}`
  if (held === null) {
    return `Enter the repo rate: none is in force yet${fetched === null ? '' : `; ${fetched}`}`
  }
  const standing = `${rateOfPpb(held.rate_ppb)} is in force since ${held.effective_from}`
  if (fetched !== null) {
    return `Fetch RBI's figures again to check the repo rate: ${standing}, and ${fetched}`
  }
  const entered = enteredTs === null ? '' : `, last entered ${daysAgo(enteredTs, now)}`
  return `Check RBI's repo rate and enter it again, changed or not: ${standing}${entered}`
}
export function RateReminder() {
  const me = useMe()
  const reminder = me.data?.reminders.find((each) => each.kind === 'risk_free_rate_stale')
  if (!reminder) {
    return null
  }
  return (
    <p role="status">
      <span>{reminderText(reminder, Date.now())}</span> <Link to="/admin/rates">Open the repo rate</Link>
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
